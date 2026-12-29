package http

import (
	"context"
	"crypto/sha256"
	"encoding/json/jsontext"
	"encoding/json/v2"
	"errors"
	"fmt"
	"io"
	"mime"
	"net/http"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"
	"uuid"

	"github.com/example/exampleservice/internal/core"
	"github.com/example/exampleservice/internal/telemetry"
)

type createWidgetRequest struct {
	Name string `json:"name"`
}

type widgetResponse struct {
	ID        string    `json:"id"`
	Name      string    `json:"name"`
	CreatedAt time.Time `json:"createdAt"`
}

type widgetPage struct {
	Items      []widgetResponse `json:"items"`
	NextCursor *string          `json:"nextCursor"`
}

func toResponse(w core.Widget) widgetResponse {
	return widgetResponse{ID: w.ID, Name: w.Name, CreatedAt: w.CreatedAt}
}

func (s *Server) getWidget(w http.ResponseWriter, r *http.Request) {
	id := r.PathValue("id")
	if _, err := uuid.Parse(id); err != nil {
		// An ID in another form cannot belong to a widget.
		s.fail(w, r, core.ErrNotFound)
		return
	}
	widget, err := s.widgets.GetWidget(r.Context(), id)
	if err != nil {
		s.fail(w, r, err)
		return
	}
	s.respond(w, r, http.StatusOK, toResponse(widget))
}

func (s *Server) listWidgets(w http.ResponseWriter, r *http.Request) {
	size, err := pageSize(r)
	if err != nil {
		s.fail(w, r, err)
		return
	}
	after, err := core.DecodeCursor(r.URL.Query().Get("cursor"))
	if err != nil {
		s.fail(w, r, err)
		return
	}
	page, err := s.widgets.ListWidgets(r.Context(), after, size)
	if err != nil {
		s.fail(w, r, err)
		return
	}
	body := widgetPage{Items: make([]widgetResponse, len(page.Widgets))}
	for i, widget := range page.Widgets {
		body.Items[i] = toResponse(widget)
	}
	if page.Next != nil {
		body.NextCursor = new(page.Next.Encode())
	}
	s.respond(w, r, http.StatusOK, body)
}

func pageSize(r *http.Request) (int, error) {
	raw := r.URL.Query().Get("pageSize")
	if raw == "" {
		return 0, nil
	}
	size, err := strconv.Atoi(raw)
	if err != nil {
		return 0, core.Invalid("pageSize", core.CodeInvalidType, "Page size must be an integer.")
	}
	if size < 1 {
		return 0, core.Invalid("pageSize", core.CodeOutOfRange, "Page size must be at least 1.")
	}
	return size, nil
}

// created is the result of a successful write.
type created struct {
	body     any
	resource string
}

func (s *Server) createWidget(ctx context.Context, tx core.Writer, body []byte) (created, error) {
	in, err := decode[createWidgetRequest](body)
	if err != nil {
		return created{}, err
	}
	widget, err := s.widgets.CreateWidget(ctx, tx, in.Name)
	if err != nil {
		return created{}, err
	}
	return created{body: toResponse(widget), resource: widget.ID}, nil
}

var validKey = regexp.MustCompile(`^[A-Za-z0-9._:-]{1,128}$`)

// idempotent runs a create in one transaction with its idempotency record. The
// audit event and the metric follow the commit, and a replay emits neither.
func (s *Server) idempotent(operation string, create func(context.Context, core.Writer, []byte) (created, error)) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		key := r.Header.Get("Idempotency-Key")
		if !validKey.MatchString(key) {
			s.fail(w, r, errInvalidKey)
			return
		}
		body, err := readJSON(r)
		if err != nil {
			s.fail(w, r, err)
			return
		}
		caller, _ := core.PrincipalFrom(r.Context())
		scope := core.IdempotencyScope{TenantID: caller.TenantID, Subject: caller.Subject, Operation: operation, Key: key}
		hash := requestHash(r, body)

		var result created
		resp, replayed, err := s.writes.Execute(r.Context(), scope, hash, func(ctx context.Context, tx core.Writer) (core.StoredResponse, error) {
			var changeErr error
			if result, changeErr = create(ctx, tx, body); changeErr != nil {
				return core.StoredResponse{}, changeErr
			}
			raw, changeErr := json.Marshal(result.body)
			return core.StoredResponse{Status: http.StatusCreated, Body: raw}, changeErr
		})
		if err != nil {
			s.fail(w, r, err)
			return
		}
		if replayed {
			w.Header().Set("Idempotency-Replayed", "true")
		} else {
			s.widgetsCreated.Add(r.Context(), 1)
			s.audit.Emit(r.Context(), telemetry.AuditEvent{
				Actor: caller.Subject, Tenant: caller.TenantID, Action: operation, Resource: result.resource, Result: telemetry.AuditSuccess,
			})
		}
		s.write(w, r, resp.Status, "application/json", resp.Body)
	}
}

// requestHash covers every value that decides what the request does. With the body
// alone, a key from /orders/1/copies would replay its answer on /orders/2/copies.
func requestHash(r *http.Request, body []byte) []byte {
	h := sha256.New()
	for _, part := range []string{r.URL.EscapedPath(), r.URL.Query().Encode()} {
		_, _ = h.Write([]byte(part + "\x00")) // neither part can hold a NUL
	}
	_, _ = h.Write(body)
	return h.Sum(nil)
}

func (s *Server) respond(w http.ResponseWriter, r *http.Request, status int, body any) {
	raw, err := json.Marshal(body)
	if err != nil {
		s.fail(w, r, fmt.Errorf("marshal response: %w", err))
		return
	}
	s.write(w, r, status, "application/json", raw)
}

func readJSON(r *http.Request) ([]byte, error) {
	if media, _, err := mime.ParseMediaType(r.Header.Get("Content-Type")); err != nil || media != "application/json" {
		return nil, errMediaType
	}
	body, err := io.ReadAll(r.Body)
	if err != nil {
		if _, tooLarge := errors.AsType[*http.MaxBytesError](err); tooLarge {
			return nil, err //nolint:wrapcheck // classify needs the type
		}
		return nil, errMalformedBody
	}
	return body, nil
}

// decode parses a request body that this service owns. It rejects unknown and
// duplicate members. It never puts the text of a JSON error in a response,
// because that text contains Go type names.
func decode[T any](body []byte) (T, error) {
	var v T
	err := json.Unmarshal(body, &v, json.RejectUnknownMembers(true))
	if err == nil {
		return v, nil
	}
	invalid, ok := errors.AsType[*json.SemanticError](err)
	if !ok {
		return v, errMalformedBody // the text of the decoder can quote the body
	}
	field := fieldPath(invalid.JSONPointer)
	if errors.Is(err, json.ErrUnknownName) {
		return v, core.Invalid(field, core.CodeUnknownField, "The field is not known.")
	}
	return v, core.Invalid(field, core.CodeInvalidType, "The value has the wrong type.")
}

// fieldPath turns the JSON Pointer /items/0/quantity into items.0.quantity.
func fieldPath(p jsontext.Pointer) string {
	return strings.Join(slices.Collect(p.Tokens()), ".")
}
