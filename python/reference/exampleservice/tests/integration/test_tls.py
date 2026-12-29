"""`sslmode=verify-full` on a real server with its own authority."""

from collections.abc import Iterator
from datetime import UTC, datetime, timedelta
from pathlib import Path

import pytest
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import NameOID
from sqlalchemy import text
from sqlalchemy.ext.asyncio import AsyncEngine
from testcontainers.community.postgres import PostgresContainer

from exampleservice.db.engine import create_engine

pytestmark = pytest.mark.integration

_INSTALL = """
set -eu
cd /var/lib/postgresql
umask 077
printf '%s' "$1" > server.crt
printf '%s' "$2" > server.key
chown postgres server.crt server.key
psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
  -c "ALTER SYSTEM SET ssl_cert_file = '/var/lib/postgresql/server.crt'" \
  -c "ALTER SYSTEM SET ssl_key_file = '/var/lib/postgresql/server.key'" \
  -c "ALTER SYSTEM SET ssl = on" \
  -c "SELECT pg_reload_conf()"
"""


def _self_signed(host: str) -> tuple[str, str]:
    key = ec.generate_private_key(ec.SECP256R1())
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, host)])
    now = datetime.now(UTC)
    certificate = (
        x509.CertificateBuilder()
        .subject_name(name)
        .issuer_name(name)
        .public_key(key.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(now - timedelta(minutes=5))
        .not_valid_after(now + timedelta(days=1))
        .add_extension(x509.SubjectAlternativeName([x509.DNSName(host)]), critical=False)
        .add_extension(x509.BasicConstraints(ca=True, path_length=0), critical=True)
        .sign(key, hashes.SHA256())
    )
    pem = serialization.Encoding.PEM
    private = key.private_bytes(
        pem, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()
    )
    return certificate.public_bytes(pem).decode(), private.decode()


@pytest.fixture(scope="module")
def authority(
    postgres: PostgresContainer, tmp_path_factory: pytest.TempPathFactory
) -> Iterator[Path]:
    """Turn TLS on in the running server and return the authority to trust."""
    certificate, key = _self_signed("localhost")
    exit_code, output = postgres.exec(["sh", "-c", _INSTALL, "install", certificate, key])
    assert exit_code == 0, output
    path = tmp_path_factory.mktemp("tls") / "authority.pem"
    path.write_text(certificate, encoding="utf-8")
    yield path
    postgres.exec(["psql", "-U", postgres.username, "-c", "ALTER SYSTEM RESET ssl"])


async def _uses_tls(engine: AsyncEngine) -> bool:
    try:
        async with engine.connect() as connection:
            statement = text("SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()")
            return bool(await connection.scalar(statement))
    finally:
        await engine.dispose()


def _engine(url: str) -> AsyncEngine:
    return create_engine(url, pool_size=1, application_name="tests")


@pytest.mark.asyncio
async def test_verified_connection_is_encrypted(database_url: str, authority: Path) -> None:
    query = f"?sslmode=verify-full&sslrootcert={authority}"

    assert await _uses_tls(_engine(database_url + query))


@pytest.mark.asyncio
async def test_unknown_authority_and_wrong_host_are_refused(
    database_url: str, authority: Path
) -> None:
    by_address = database_url.replace("localhost", "127.0.0.1")
    assert by_address != database_url

    for url in (
        f"{database_url}?sslmode=verify-full",
        f"{by_address}?sslmode=verify-full&sslrootcert={authority}",
    ):
        with pytest.raises(OSError, match="certificate verify failed"):
            await _uses_tls(_engine(url))
