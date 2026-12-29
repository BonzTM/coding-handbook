"""Token rules and key caching. Rules: platform/security.md."""

import asyncio
import json
import time
from typing import Any

import httpx2
import jwt
import pytest
import pytest_asyncio
from cryptography.hazmat.primitives.asymmetric import ec, rsa

from exampleservice.clients.identity import SigningKeys, TokenAuthenticator
from exampleservice.core.errors import DependencyUnavailableError, InvalidTokenError
from tests.platform_fixtures import load

_ISSUER = "https://identity.example.com"
_RSA = rsa.generate_private_key(public_exponent=65537, key_size=2048)
_EC = ec.generate_private_key(ec.SECP256R1())
_OTHER = rsa.generate_private_key(public_exponent=65537, key_size=2048)


def _jwks() -> dict[str, Any]:
    rsa_key = json.loads(jwt.algorithms.RSAAlgorithm.to_jwk(_RSA.public_key()))
    ec_key = json.loads(jwt.algorithms.ECAlgorithm.to_jwk(_EC.public_key()))
    return {"keys": [{**rsa_key, "kid": "rsa"}, {**ec_key, "kid": "ec"}]}


class Provider:
    """Discovery and JWKS endpoints with a controllable outage and clock."""

    def __init__(self) -> None:
        self.fetches = 0
        self.is_down = False
        self.hangs = False
        self.now = 1000.0
        self.issuer = _ISSUER
        self.jwks = _jwks()
        client = httpx2.AsyncClient(transport=httpx2.MockTransport(self.answer))
        self.keys = SigningKeys(client, _ISSUER, monotonic=lambda: self.now)
        self.authenticator = TokenAuthenticator(self.keys, issuer=_ISSUER, audience="orders")

    async def answer(self, request: httpx2.Request) -> httpx2.Response:
        if self.hangs:
            await asyncio.Event().wait()
        if self.is_down:
            raise httpx2.ConnectError("down")
        if request.url.path == "/.well-known/openid-configuration":
            self.fetches += 1
            body = {"issuer": self.issuer, "jwks_uri": f"{_ISSUER}/keys", "added": True}
            return httpx2.Response(200, json=body)
        return httpx2.Response(200, json=self.jwks)


def _claims(**changes: Any) -> dict[str, Any]:
    now = int(time.time())
    claims = {**load("access-token-claims.json"), "iat": now, "exp": now + 300, **changes}
    return {name: value for name, value in claims.items() if value is not None}


def _token(
    claims: dict[str, Any],
    *,
    key: Any = _RSA,
    algorithm: str = "RS256",
    kid: str | None = "rsa",
    typ: str | None = "at+jwt",
) -> str:
    return jwt.encode(claims, key, algorithm, headers={"typ": typ} | ({"kid": kid} if kid else {}))


@pytest_asyncio.fixture
async def provider() -> Provider:
    """Return a healthy provider whose keys are loaded."""
    provider = Provider()
    await provider.keys.refresh()
    return provider


@pytest.mark.asyncio
async def test_platform_token_yields_the_principal(provider: Provider) -> None:
    principal = await provider.authenticator.authenticate(_token(_claims(added="claim")))

    assert (principal.subject, principal.tenant_id) == ("user-1", "tenant-1")
    assert principal.roles == {"orders.reader", "orders.writer"}


@pytest.mark.asyncio
async def test_other_permitted_forms_are_accepted(provider: Provider) -> None:
    for token in (
        _token(_claims(), key=_EC, algorithm="ES256", kid="ec"),
        _token(_claims(), typ="application/at+jwt"),
        _token(_claims(aud="orders")),
        _token(_claims(exp=int(time.time()) - 30)),  # inside the clock-skew limit
    ):
        assert (await provider.authenticator.authenticate(token)).subject == "user-1"


@pytest.mark.asyncio
async def test_token_without_roles_has_no_permission(provider: Provider) -> None:
    principal = await provider.authenticator.authenticate(_token(_claims(roles=None)))

    assert principal.roles == frozenset()


def _denied() -> dict[str, str | None]:
    now = int(time.time())
    return {
        "absent": None,
        "not a token": "abc",
        "wrong signature": _token(_claims(), key=_OTHER),
        "unknown key": _token(_claims(), kid="unknown"),
        "no key id": _token(_claims(), kid=None),
        "algorithm none": _token(_claims(), key=None, algorithm="none"),
        "shared secret": _token(_claims(), key="s" * 32, algorithm="HS256"),
        "algorithm outside the list": _token(_claims(), algorithm="RS512"),
        "ID token type": _token(_claims(), typ="JWT"),
        "no type": _token(_claims(), typ=None),
        "wrong issuer": _token(_claims(iss="https://other.example.com")),
        "wrong audience": _token(_claims(aud=["billing"])),
        "no audience": _token(_claims(aud=None)),
        "expired": _token(_claims(exp=now - 120)),
        "no expiry": _token(_claims(exp=None)),
        "not yet valid": _token(_claims(nbf=now + 120)),
        "no subject": _token(_claims(sub=None)),
        "empty subject": _token(_claims(sub="")),
        "no tenant": _token(_claims(tenant_id=None)),
        "empty tenant": _token(_claims(tenant_id="")),
        "roles as text": _token(_claims(roles="orders.writer")),
    }


@pytest.mark.parametrize("case", list(_denied()))
@pytest.mark.asyncio
async def test_invalid_tokens_are_rejected(provider: Provider, case: str) -> None:
    with pytest.raises(InvalidTokenError):
        await provider.authenticator.authenticate(_denied()[case])


@pytest.mark.asyncio
async def test_unknown_keys_refresh_at_most_once_per_minute(provider: Provider) -> None:
    unknown = _token(_claims(), kid="unknown")
    for _ in range(3):
        with pytest.raises(InvalidTokenError):
            await provider.authenticator.authenticate(unknown)
    assert provider.fetches == 1

    provider.now += 60
    with pytest.raises(InvalidTokenError):
        await provider.authenticator.authenticate(unknown)
    assert provider.fetches == 2


@pytest.mark.asyncio
async def test_new_key_is_found_and_withdrawn_key_stops_working(provider: Provider) -> None:
    old, new = _token(_claims()), _token(_claims(), key=_EC, algorithm="ES256", kid="new")
    provider.jwks = {"keys": [{**provider.jwks["keys"][1], "kid": "new"}]}
    provider.now += 60

    assert (await provider.authenticator.authenticate(new)).subject == "user-1"
    with pytest.raises(InvalidTokenError):
        await provider.authenticator.authenticate(old)


@pytest.mark.asyncio
async def test_known_key_never_waits_for_a_hanging_provider(provider: Provider) -> None:
    provider.hangs = True
    provider.now += 23 * 3600
    refresh = asyncio.create_task(provider.keys.refresh())
    await asyncio.sleep(0)  # the refresh now holds the lock

    async with asyncio.timeout(1):
        principal = await provider.authenticator.authenticate(_token(_claims()))

    assert principal.subject == "user-1"
    assert not refresh.done()
    refresh.cancel()
    await asyncio.gather(refresh, return_exceptions=True)


@pytest.mark.asyncio
async def test_cached_keys_survive_an_outage_for_one_day_only(provider: Provider) -> None:
    provider.is_down = True
    provider.now += 24 * 3600 - 1
    with pytest.raises(DependencyUnavailableError):
        await provider.keys.refresh()
    assert (await provider.authenticator.authenticate(_token(_claims()))).subject == "user-1"

    provider.now += 1
    with pytest.raises(DependencyUnavailableError):
        await provider.authenticator.authenticate(_token(_claims()))
    with pytest.raises(DependencyUnavailableError):
        await provider.keys.ensure_loaded()

    provider.is_down = False
    await provider.keys.ensure_loaded()
    assert (await provider.authenticator.authenticate(_token(_claims()))).subject == "user-1"


@pytest.mark.asyncio
async def test_explicit_key_address_replaces_discovery(provider: Provider) -> None:
    client = httpx2.AsyncClient(transport=httpx2.MockTransport(provider.answer))
    keys = SigningKeys(client, _ISSUER, jwks_url=f"{_ISSUER}/keys")
    before = provider.fetches

    await keys.ensure_loaded()
    await keys.ping()

    assert provider.fetches == before


@pytest.mark.parametrize("failure", ["down", "other issuer", "no keys", "no key ID"])
@pytest.mark.asyncio
async def test_service_is_not_ready_until_the_first_fetch(failure: str) -> None:
    provider = Provider()
    provider.is_down = failure == "down"
    provider.issuer = "https://other.example.com" if failure == "other issuer" else _ISSUER
    if failure == "no keys":
        provider.jwks = {"keys": []}
    if failure == "no key ID":
        provider.jwks = {"keys": [{**key, "kid": None} for key in provider.jwks["keys"]]}
    with pytest.raises(DependencyUnavailableError):
        await provider.keys.ensure_loaded()

    provider.is_down, provider.issuer, provider.jwks = False, _ISSUER, _jwks()
    provider.now += 1
    await provider.keys.ensure_loaded()
