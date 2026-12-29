"""Validated process settings."""

from ipaddress import ip_network
from typing import Literal, Self

from pydantic import (
    Field,
    HttpUrl,
    SecretStr,
    ValidationError,
    field_validator,
    model_validator,
)
from pydantic_settings import BaseSettings, SettingsConfigDict
from sqlalchemy import make_url
from sqlalchemy.exc import ArgumentError

VERIFIED_TLS = "verify-full"
_RELAXED_ENVIRONMENTS = frozenset({"development", "test"})


class DatabaseSettings(BaseSettings):
    """The part that a migration job needs."""

    model_config = SettingsConfigDict(extra="forbid", frozen=True, hide_input_in_errors=True)

    app_env: str = Field(default="production", pattern=r"^[a-z][a-z0-9-]*$")
    database_url: SecretStr

    @model_validator(mode="after")
    def _database_is_verified(self) -> Self:
        """Refuse a weaker mode. The driver falls back to plaintext without an error."""
        try:
            mode = make_url(self.database_url.get_secret_value()).query.get("sslmode")
        except ArgumentError:
            raise ValueError("DATABASE_URL is not a URL") from None
        if mode != VERIFIED_TLS and self.app_env not in _RELAXED_ENVIRONMENTS:
            raise ValueError("DATABASE_URL needs sslmode=verify-full outside development")
        return self


class Settings(DatabaseSettings):
    """Complete immutable settings graph, constructed once at startup."""

    log_level: Literal["debug", "info", "warn", "error"] = "info"

    http_host: str = "127.0.0.1"
    http_port: int = Field(default=8080, ge=0, le=65535)
    http_trusted_proxies: str = "127.0.0.1"
    http_concurrency: int = Field(default=100, ge=1, le=10_000)
    http_keep_alive_seconds: int = Field(default=120, ge=1, le=3600)
    http_max_body_bytes: int = Field(default=1024 * 1024, ge=1, le=100 * 1024 * 1024)
    request_timeout_seconds: float = Field(default=10.0, gt=0, le=120)

    shutdown_delay_seconds: int = Field(default=5, ge=0, le=60)
    shutdown_work_seconds: int = Field(default=15, ge=1, le=300)
    shutdown_close_seconds: int = Field(default=5, ge=1, le=60)

    auth_enabled: bool = True
    auth_issuer: str | None = Field(default=None, pattern=r"^https?://\S+$")
    auth_audience: str | None = Field(default=None, min_length=1)
    auth_jwks_url: HttpUrl | None = None

    database_pool_size: int = Field(default=5, ge=1, le=100)

    catalog_base_url: HttpUrl
    catalog_api_key: SecretStr
    catalog_attempt_timeout_seconds: float = Field(default=3.0, gt=0, le=30)
    catalog_total_timeout_seconds: float = Field(default=9.0, gt=0, le=60)
    catalog_max_attempts: int = Field(default=3, ge=1, le=5)
    catalog_concurrency: int = Field(default=8, ge=1, le=100)

    retention_interval_seconds: float = Field(default=300.0, gt=0, le=86_400)

    otel_service_name: str = Field(default="exampleservice", min_length=1)
    otel_exporter_otlp_endpoint: HttpUrl | None = None

    @field_validator("http_trusted_proxies")
    @classmethod
    def _proxies_are_networks(cls, value: str) -> str:
        """Reject `*`. Every caller could then choose the address in the audit record."""
        for item in value.split(","):
            ip_network(item.strip())
        return value

    @model_validator(mode="after")
    def _authentication_is_complete(self) -> Self:
        if not self.auth_enabled:
            if self.app_env not in _RELAXED_ENVIRONMENTS:
                raise ValueError("AUTH_ENABLED=false requires APP_ENV=development or test")
        elif self.auth_issuer is None or self.auth_audience is None:
            raise ValueError("AUTH_ISSUER and AUTH_AUDIENCE are required")
        return self


def load_settings() -> Settings:
    """Read required settings from the process environment."""
    # BaseSettings supplies required fields from the environment at runtime;
    # mypy sees only the generated constructor and cannot represent that path.
    return Settings()  # type: ignore[call-arg]


def load_database_settings() -> DatabaseSettings:
    """Read only the database settings, for migrations."""
    # The same limit applies as in load_settings.
    return DatabaseSettings()  # type: ignore[call-arg]


def describe_errors(error: ValidationError) -> list[str]:
    """Name each invalid key without the value, which can be a secret."""
    details = error.errors(include_input=False, include_url=False, include_context=False)
    return [
        f"{'.'.join(map(str, item['loc'])).upper() or 'SETTINGS'}: {item['msg']}"
        for item in details
    ]
