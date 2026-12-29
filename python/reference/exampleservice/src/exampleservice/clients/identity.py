"""Access-token validation against one OpenID Connect provider.

Rules: platform/security.md, "User And Service Tokens".
"""

import asyncio
import logging
import math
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
_UNKNOWN_KEY_INTERVAL_SECONDS = 60.0
_MAX_AGE_SECONDS = 24 * 3600.0
_FETCH_TIMEOUT_SECONDS = 3.0
_MAX_DOCUMENT_BYTES = 256 * 1024


class _Discovery(BaseModel):
    model_config = ConfigDict(extra="ignore", strict=True, hide_input_in_errors=True)

    issuer: str
    jwks_uri: str


class _Claims(BaseModel):
    """The claims that this service uses. Tokens may carry more."""

    model_config = ConfigDict(extra="ignore", strict=True, hide_input_in_errors=True)

    sub: str = Field(min_length=1)
    tenant_id: str = Field(min_length=1)
    roles: list[str] = []


class SigningKeys:
    """Provider keys. A worker replaces them, so a known key never waits for the provider."""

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
        self._loaded_at: float | None = None
        self._attempted_at: float | None = None
        self._lock = asyncio.Lock()

    async def refresh(self) -> bool:
        """Replace the key set. This is one worker pass. A failure keeps the old set."""
        async with self._lock:
            await self._replace()
        return False

    async def ensure_loaded(self) -> None:
        """Raise unless a usable key set exists. Readiness calls this."""
        async with self._lock:
            if not self._is_usable():
                await self._replace()

    async def ping(self) -> None:
        """Raise when the provider does not answer."""
        await self._get(self._jwks_url or self._discovery_url())

    async def find(self, key_id: str) -> jwt.PyJWK | None:
        """Return the key. Only an unknown key can wait for the provider."""
        if not self._is_usable():
            raise DependencyUnavailableError("identity provider")
        if key_id not in self._keys:
            await self._look_for_new_key()
        return self._keys.get(key_id)

    async def _look_for_new_key(self) -> None:
        async with self._lock:
            if self._age(self._attempted_at) < _UNKNOWN_KEY_INTERVAL_SECONDS:
                return
            try:
                await self._replace()
            except DependencyUnavailableError as error:
                cause = type(error.__cause__).__name__
                _LOGGER.warning("signing key refresh failed", extra={"error_type": cause})

    async def _replace(self) -> None:
        self._attempted_at = self._monotonic()
        try:
            async with asyncio.timeout(_FETCH_TIMEOUT_SECONDS):
                self._keys = await self._fetch()
        except (
            TimeoutError,
            httpx2.HTTPError,
            ResponseTooLargeError,
            ValueError,
            jwt.PyJWTError,
        ) as error:
            raise DependencyUnavailableError("identity provider") from error
        self._loaded_at = self._monotonic()

    def _is_usable(self) -> bool:
        return self._age(self._loaded_at) < _MAX_AGE_SECONDS

    def _age(self, instant: float | None) -> float:
        return math.inf if instant is None else self._monotonic() - instant

    async def _fetch(self) -> dict[str, jwt.PyJWK]:
        url = self._jwks_url or await self._discover()
        key_set = jwt.PyJWKSet.from_json((await self._get(url)).decode())
        keys = {key.key_id: key for key in key_set.keys if key.key_id}
        if not keys:
            raise ValueError("key set names no key")
        return keys

    async def _discover(self) -> str:
        discovery = _Discovery.model_validate_json(await self._get(self._discovery_url()))
        if discovery.issuer != self._issuer:
            raise ValueError("discovery document names another issuer")
        return discovery.jwks_uri

    def _discovery_url(self) -> str:
        return f"{self._issuer.removesuffix('/')}/.well-known/openid-configuration"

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
