"""Access-token validation against one OpenID Connect provider.

Rules: platform/security.md, "User And Service Tokens".
"""

import asyncio
import logging
import time
from collections.abc import Callable
from typing import Any

import httpx2
import jwt
from pydantic import BaseModel, ConfigDict, Field, ValidationError

from exampleservice.clients.http import ResponseTooLargeError, get_bounded
from exampleservice.core.errors import DependencyUnavailableError, InvalidTokenError
from exampleservice.core.identity import Principal, TenantId

_LOGGER = logging.getLogger(__name__)
_ALGORITHMS = ("RS256", "ES256")
_TOKEN_TYPES = frozenset({"at+jwt", "application/at+jwt"})
_CLOCK_SKEW_SECONDS = 60
_REFRESH_INTERVAL_SECONDS = 60.0
_REFRESH_AGE_SECONDS = 3600.0
_MAX_DOCUMENT_BYTES = 256 * 1024


class _Discovery(BaseModel):
    model_config = ConfigDict(extra="ignore", strict=True)

    issuer: str
    jwks_uri: str


class _Claims(BaseModel):
    """The claims that this service uses. Tokens may carry more."""

    model_config = ConfigDict(extra="ignore", strict=True)

    sub: str = Field(min_length=1)
    tenant_id: str = Field(min_length=1)
    roles: list[str] = []


class SigningKeys:
    """Provider keys. They never expire here, so a provider outage does not stop validation."""

    def __init__(
        self,
        client: httpx2.AsyncClient,
        issuer: str,
        *,
        jwks_url: str | None = None,
        monotonic: Callable[[], float] = time.monotonic,
    ) -> None:
        self._client = client
        self._issuer = issuer
        self._jwks_url = jwks_url
        self._monotonic = monotonic
        self._keys: dict[str, jwt.PyJWK] = {}
        self._attempted_at: float | None = None
        self._lock = asyncio.Lock()

    async def ensure_loaded(self) -> None:
        """Fetch the first key set. Readiness calls this until it succeeds."""
        if not self._keys:
            await self._refresh()
        if not self._keys:
            raise DependencyUnavailableError("identity provider")

    async def find(self, key_id: str) -> jwt.PyJWK | None:
        """Return the key. Look for a new set when the key is unknown or the set is old."""
        await self.ensure_loaded()
        limit = _REFRESH_AGE_SECONDS if key_id in self._keys else _REFRESH_INTERVAL_SECONDS
        if self._monotonic() - (self._attempted_at or 0.0) >= limit:
            await self._refresh()
        return self._keys.get(key_id)

    async def _refresh(self) -> None:
        observed = self._attempted_at
        async with self._lock:
            if self._attempted_at != observed:
                return  # another request refreshed while this one waited
            self._attempted_at = self._monotonic()
            try:
                self._keys = await self._fetch()
            except (httpx2.HTTPError, ResponseTooLargeError, ValueError, jwt.PyJWTError) as error:
                _LOGGER.warning(
                    "signing key refresh failed", extra={"error_type": type(error).__name__}
                )

    async def _fetch(self) -> dict[str, jwt.PyJWK]:
        url = self._jwks_url or await self._discover()
        key_set = jwt.PyJWKSet.from_json((await self._get(url)).decode())
        return {key.key_id: key for key in key_set.keys if key.key_id}

    async def _discover(self) -> str:
        base = self._issuer.removesuffix("/")
        document = await self._get(f"{base}/.well-known/openid-configuration")
        discovery = _Discovery.model_validate_json(document)
        if discovery.issuer != self._issuer:
            raise ValueError("discovery document names another issuer")
        return discovery.jwks_uri

    async def _get(self, url: str) -> bytes:
        response = await get_bounded(self._client, url, max_bytes=_MAX_DOCUMENT_BYTES)
        return response.raise_for_status().content


class TokenAuthenticator:
    """Turn a bearer token into a principal, or raise InvalidTokenError."""

    def __init__(self, keys: SigningKeys, *, issuer: str, audience: str) -> None:
        self._keys = keys
        self._issuer = issuer
        self._audience = audience

    async def authenticate(self, token: str | None) -> Principal:
        """Check every rule. The caller never learns which one failed."""
        if token is None:
            raise InvalidTokenError
        try:
            key = await self._keys.find(_key_id(token))
            if key is None:
                raise InvalidTokenError
            claims = _Claims.model_validate(self._verify(token, key))
        except (jwt.PyJWTError, ValidationError) as error:
            raise InvalidTokenError from error
        return Principal(claims.sub, TenantId(claims.tenant_id), frozenset(claims.roles))

    def _verify(self, token: str, key: jwt.PyJWK) -> dict[str, Any]:
        return jwt.decode(
            token,
            key,
            algorithms=_ALGORITHMS,
            audience=self._audience,
            issuer=self._issuer,
            leeway=_CLOCK_SKEW_SECONDS,
            options={"require": ["exp", "iss", "aud", "sub"]},
        )


class DevelopmentAuthenticator:
    """Fixed principal. Settings allow this only outside production."""

    async def authenticate(self, _token: str | None) -> Principal:
        """Return the local developer for every request."""
        roles = frozenset({"orders.reader", "orders.writer"})
        return Principal("local-developer", TenantId("local"), roles)


def _key_id(token: str) -> str:
    header = jwt.get_unverified_header(token)
    key_id = header.get("kid")
    if str(header.get("typ", "")).lower() not in _TOKEN_TYPES or not isinstance(key_id, str):
        raise InvalidTokenError
    return key_id
