package core

import (
	"encoding/base64"
	"encoding/json/v2"
	"time"
	"uuid"
)

// Cursor is the position of the last widget on a page.
type Cursor struct {
	CreatedAt time.Time `json:"t"`
	ID        string    `json:"i"`
}

// Encode returns the opaque form that a client sends back.
func (c Cursor) Encode() string {
	raw, err := json.Marshal(c)
	if err != nil {
		// Both fields always marshal, so this is a programming error.
		panic("core: marshal cursor: " + err.Error())
	}
	return base64.RawURLEncoding.EncodeToString(raw)
}

// DecodeCursor parses the opaque form. An empty token means the first page. The
// token comes from the client, so every part of it is checked.
func DecodeCursor(token string) (*Cursor, error) {
	if token == "" {
		return nil, nil //nolint:nilnil // no cursor is a valid result
	}
	invalid := Invalid("cursor", CodeInvalidFormat, "Cursor is not valid.")
	raw, err := base64.RawURLEncoding.DecodeString(token)
	if err != nil {
		return nil, invalid
	}
	var c Cursor
	if err := json.Unmarshal(raw, &c, json.RejectUnknownMembers(true)); err != nil {
		return nil, invalid
	}
	if _, err := uuid.Parse(c.ID); err != nil || c.CreatedAt.IsZero() {
		return nil, invalid
	}
	return &c, nil
}
