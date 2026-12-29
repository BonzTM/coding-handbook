"""DATABASE_URL translation."""

import ssl

import pytest

from exampleservice.db.engine import driver_options


@pytest.mark.parametrize("scheme", ["postgres", "postgresql"])
@pytest.mark.parametrize("mode", [None, "disable", "require"])
def test_shared_url_becomes_driver_options(scheme: str, mode: str | None) -> None:
    query = f"?sslmode={mode}" if mode else ""

    url, tls = driver_options(f"{scheme}://u:p@db/app{query}")

    assert url.render_as_string(hide_password=False) == "postgresql+asyncpg://u:p@db/app"
    assert tls == ({"ssl": mode} if mode else {})


@pytest.mark.parametrize("root", ["", "&sslrootcert=system"])
def test_verified_mode_checks_the_name_against_the_system_store(root: str) -> None:
    url, tls = driver_options(f"postgresql://u:p@db/app?sslmode=verify-full{root}")

    context = tls["ssl"]
    assert isinstance(context, ssl.SSLContext)
    assert context.check_hostname
    assert context.verify_mode is ssl.CERT_REQUIRED
    assert not url.query


def test_missing_authority_file_stops_the_start() -> None:
    with pytest.raises(FileNotFoundError):
        driver_options("postgresql://u:p@db/app?sslmode=verify-full&sslrootcert=/absent.pem")
