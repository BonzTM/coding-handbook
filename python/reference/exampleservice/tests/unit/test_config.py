"""Fail-fast settings that never print a secret."""

from collections.abc import Callable

import pytest
from pydantic import ValidationError

from exampleservice.__main__ import main
from exampleservice.config import (
    DatabaseSettings,
    Settings,
    describe_errors,
    load_database_settings,
    load_settings,
)

_COMPLETE = {
    "DATABASE_URL": "postgresql://app:db-secret@db/app?sslmode=verify-full",
    "AUTH_ISSUER": "https://identity.example.com",
    "AUTH_AUDIENCE": "orders",
    "CATALOG_BASE_URL": "https://catalog.example.com",
    "CATALOG_API_KEY": "catalog-secret",
}


@pytest.fixture
def environment(monkeypatch: pytest.MonkeyPatch) -> pytest.MonkeyPatch:
    """Provide exactly the required variables."""
    for name in (*Settings.model_fields, *_COMPLETE):
        monkeypatch.delenv(name.upper(), raising=False)
    for name, value in _COMPLETE.items():
        monkeypatch.setenv(name, value)
    return monkeypatch


@pytest.mark.usefixtures("environment")
def test_defaults_are_production_values_inside_the_pod_grace() -> None:
    settings = load_settings()

    assert (settings.app_env, settings.auth_enabled, settings.http_port) == (
        "production",
        True,
        8080,
    )
    shutdown = (
        settings.shutdown_delay_seconds
        + settings.shutdown_work_seconds
        + settings.shutdown_close_seconds
    )
    assert shutdown < 30
    assert settings.http_keep_alive_seconds > 90  # the longest idle timeout of a common proxy
    assert "secret" not in repr(settings)


@pytest.mark.parametrize("missing", list(_COMPLETE))
def test_missing_value_stops_the_start_and_names_the_key(
    environment: pytest.MonkeyPatch, missing: str
) -> None:
    environment.delenv(missing)

    with pytest.raises(SystemExit) as stopped:
        main()

    message = str(stopped.value.code)
    assert missing in message
    assert "secret" not in message


@pytest.mark.parametrize(
    "query",
    [
        "",
        "?sslmode=prefer",
        "?sslmode=require",
        "?sslmode=verify-ca",
        "?ssl=verify-full",
        "?sslmode=verify-full&sslmode=disable",
    ],
)
@pytest.mark.parametrize("load", [load_settings, load_database_settings])
def test_weaker_database_tls_stops_the_start_outside_development(
    environment: pytest.MonkeyPatch, load: Callable[[], DatabaseSettings], query: str
) -> None:
    environment.setenv("DATABASE_URL", f"postgresql://app:db-secret@db/app{query}")

    with pytest.raises(ValidationError, match="sslmode=verify-full") as refused:
        load()
    assert "secret" not in "".join(describe_errors(refused.value))
    assert "secret" not in str(refused.value)  # a migration job prints the exception itself

    environment.setenv("APP_ENV", "development")
    load()


@pytest.mark.parametrize(
    ("name", "value"),
    [("DATABASE_URL", "db-secret"), ("HTTP_TRUSTED_PROXIES", "*"), ("HTTP_TRUSTED_PROXIES", "")],
)
def test_malformed_value_names_the_key_only(
    environment: pytest.MonkeyPatch, name: str, value: str
) -> None:
    environment.setenv(name, value)

    with pytest.raises(ValidationError) as refused:
        load_settings()

    message = "".join(describe_errors(refused.value))
    assert name in message
    assert "secret" not in message


@pytest.mark.parametrize("name", [None, "production", "staging"])
def test_authentication_cannot_be_off_outside_development(
    environment: pytest.MonkeyPatch, name: str | None
) -> None:
    environment.setenv("AUTH_ENABLED", "false")
    if name is not None:
        environment.setenv("APP_ENV", name)

    with pytest.raises(ValidationError, match="AUTH_ENABLED"):
        load_settings()


@pytest.mark.parametrize("name", ["development", "test"])
def test_authentication_can_be_off_in_development(
    environment: pytest.MonkeyPatch, name: str
) -> None:
    environment.setenv("AUTH_ENABLED", "false")
    environment.setenv("APP_ENV", name)
    environment.delenv("AUTH_ISSUER")
    environment.delenv("AUTH_AUDIENCE")

    assert not load_settings().auth_enabled
