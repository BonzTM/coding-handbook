#!/usr/bin/env python3
"""Get an access token from the local identity provider, and check it against the platform security contract.

python3 get_token.py writer         a user with both roles
python3 get_token.py reader         a user without widgets.writer
python3 get_token.py fulfillment    a service, with the client credentials grant

The decoded token goes to standard error and the token to standard output, so that
TOKEN=$(python3 get_token.py writer) works. The signature is not checked here.
"""

import base64
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ISSUER = "http://localhost:8090/realms/suite"
AUDIENCE = "widgets"


def grant(name: str) -> dict[str, str]:
    if name == "fulfillment":
        return {
            "grant_type": "client_credentials",
            "client_id": name,
            "client_secret": "local-only-fulfillment",
        }
    return {
        "grant_type": "password",
        "client_id": "command-line",
        "username": name,
        "password": "local-only",
    }


def request_token(name: str) -> str:
    body = urllib.parse.urlencode(grant(name)).encode()
    url = f"{ISSUER}/protocol/openid-connect/token"
    with urllib.request.urlopen(url, body, timeout=10) as response:  # noqa: S310 -- a fixed local address
        return str(json.load(response)["access_token"])


def decode(part: str) -> dict[str, object]:
    return dict(json.loads(base64.urlsafe_b64decode(part + "=" * (-len(part) % 4))))


def failed_checks(header: dict[str, object], claims: dict[str, object]) -> list[str]:
    audience = claims.get("aud", [])
    roles = claims.get("roles")
    checks = {
        "typ": header.get("typ") in ("at+jwt", "application/at+jwt"),
        "alg": header.get("alg") in ("RS256", "ES256"),
        "kid": bool(header.get("kid")),
        "iss": claims.get("iss") == ISSUER,
        "aud": AUDIENCE in (audience if isinstance(audience, list) else [audience]),
        "exp": float(str(claims.get("exp", 0))) > time.time(),
        "sub": bool(claims.get("sub")),
        "tenant_id": bool(claims.get("tenant_id")),
        "roles": isinstance(roles, list) and bool(roles),
    }
    return [name for name, passed in checks.items() if not passed]


def main() -> None:
    try:
        token = request_token(sys.argv[1] if len(sys.argv) > 1 else "writer")
    except urllib.error.URLError as error:
        sys.exit(f"no token from {ISSUER}: {error}")
    header, claims = (decode(part) for part in token.split(".")[:2])
    sys.stderr.write(json.dumps({"header": header, "claims": claims}, indent=2) + "\n")
    if failed := failed_checks(header, claims):
        sys.exit(f"the token fails these checks of security.md: {', '.join(failed)}")
    sys.stdout.write(token + "\n")


if __name__ == "__main__":
    main()
