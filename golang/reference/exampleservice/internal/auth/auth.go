// Package auth validates OAuth 2.0 access tokens in JWT form. The rules come
// from platform/security.md, RFC 9068 and RFC 8725.
package auth

import (
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/golang-jwt/jwt/v5"

	"github.com/example/exampleservice/internal/core"
)

// ErrInvalidToken covers every validation failure. The caller must not learn
// which check failed. The wrapped error is for the log.
var ErrInvalidToken = errors.New("invalid access token")

const clockSkew = time.Minute

// The token never selects the algorithm. This list closes "alg": "none" and the
// attack that signs an HMAC token with the public key.
var allowedAlgorithms = []string{"RS256", "ES256"}

type claims struct {
	jwt.RegisteredClaims

	TenantID string   `json:"tenant_id"`
	Roles    []string `json:"roles"`
}

// validator checks one token against the keys of a key source.
type validator struct {
	parser *jwt.Parser
}

func newValidator(issuer, audience string, now func() time.Time) validator {
	return validator{jwt.NewParser(
		jwt.WithValidMethods(allowedAlgorithms),
		jwt.WithIssuer(issuer),
		jwt.WithAudience(audience),
		jwt.WithExpirationRequired(),
		jwt.WithLeeway(clockSkew),
		jwt.WithTimeFunc(now),
	)}
}

// reason returns the fixed error of the library for a failure. The complete text can
// quote a claim or the key ID of the token.
func reason(err error) error {
	for _, known := range []error{
		jwt.ErrTokenExpired, jwt.ErrTokenNotValidYet, jwt.ErrTokenUsedBeforeIssued, jwt.ErrTokenInvalidIssuer, jwt.ErrTokenInvalidAudience,
		jwt.ErrTokenRequiredClaimMissing, jwt.ErrTokenSignatureInvalid, jwt.ErrTokenUnverifiable, jwt.ErrTokenMalformed, jwt.ErrTokenInvalidClaims,
	} {
		if errors.Is(err, known) {
			return known
		}
	}
	return errors.New("the token does not pass the validation")
}

func (v validator) validate(raw string, key jwt.Keyfunc) (core.Principal, error) {
	var c claims
	token, err := v.parser.ParseWithClaims(raw, &c, key)
	if err != nil {
		return core.Principal{}, fmt.Errorf("%w: %w", ErrInvalidToken, reason(err))
	}
	if !isAccessToken(token) {
		return core.Principal{}, fmt.Errorf("%w: typ is not at+jwt", ErrInvalidToken)
	}
	if c.Subject == "" || c.TenantID == "" {
		return core.Principal{}, fmt.Errorf("%w: sub or tenant_id is missing", ErrInvalidToken)
	}
	roles := make([]core.Role, len(c.Roles))
	for i, role := range c.Roles {
		roles[i] = core.Role(role)
	}
	return core.Principal{Subject: c.Subject, TenantID: c.TenantID, Roles: roles}, nil
}

// isAccessToken rejects an ID token of the same provider.
func isAccessToken(token *jwt.Token) bool {
	typ, ok := token.Header["typ"].(string)
	return ok && (strings.EqualFold(typ, "at+jwt") || strings.EqualFold(typ, "application/at+jwt"))
}
