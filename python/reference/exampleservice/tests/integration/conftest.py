"""One migrated PostgreSQL container for the suite, clean tables for each test."""

import re
from collections.abc import AsyncIterator, Iterator
from pathlib import Path

import pytest
import pytest_asyncio
from alembic import command
from alembic.config import Config
from opentelemetry.instrumentation.sqlalchemy import SQLAlchemyInstrumentor
from sqlalchemy import text
from sqlalchemy.ext.asyncio import AsyncEngine
from testcontainers.community.postgres import PostgresContainer

from exampleservice.db.engine import Sessions, create_engine, create_sessions

_ROOT = Path(__file__).parents[2]


def _postgres_image() -> str:
    compose = (_ROOT / "docker-compose.yml").read_text(encoding="utf-8")
    found = re.search(r"image: (postgres:\S+)", compose)
    assert found is not None
    return found[1]


@pytest.fixture(scope="session")
def alembic_config() -> Config:
    """Return the committed migration configuration."""
    return Config(_ROOT / "alembic.ini")


@pytest.fixture(scope="session")
def postgres() -> Iterator[PostgresContainer]:
    """Start the PostgreSQL version that development uses."""
    with PostgresContainer(_postgres_image(), driver=None, mem_limit="1g") as container:
        yield container


# As in production: one user owns the schema, and the application can only use its tables.
_USERS = """
CREATE ROLE migrator LOGIN PASSWORD 'migrator';
CREATE ROLE application LOGIN PASSWORD 'application';
ALTER SCHEMA public OWNER TO migrator;
ALTER DEFAULT PRIVILEGES FOR ROLE migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO application;
"""


@pytest.fixture(scope="session")
def database_url(postgres: PostgresContainer, alembic_config: Config) -> Iterator[str]:
    """Migrate as the owner of the schema and return the URL of the application user."""
    administrator = f"{postgres.username}:{postgres.password}@"
    url: str = postgres.get_connection_url()
    assert administrator in url
    psql = f'psql -v ON_ERROR_STOP=1 -U {postgres.username} -d {postgres.dbname} -c "$1"'
    exit_code, output = postgres.exec(["sh", "-c", psql, "users", _USERS])
    assert exit_code == 0, output
    with pytest.MonkeyPatch.context() as environment:
        environment.setenv("APP_ENV", "test")
        environment.setenv("DATABASE_URL", url.replace(administrator, "migrator:migrator@"))
        command.upgrade(alembic_config, "head")
        yield url.replace(administrator, "application:application@")


@pytest_asyncio.fixture
async def engine(database_url: str) -> AsyncIterator[AsyncEngine]:
    """Return an engine over empty tables."""
    engine = create_engine(database_url, pool_size=5, application_name="tests")
    async with engine.begin() as connection:
        await connection.execute(text("DELETE FROM orders"))
        await connection.execute(text("DELETE FROM idempotency_records"))
    yield engine
    await engine.dispose()


@pytest.fixture
def sessions(engine: AsyncEngine) -> Sessions:
    """Return the production session factory."""
    return create_sessions(engine)


@pytest.fixture
def instrumentor() -> Iterator[None]:
    """Undo the instrumentation. The library accepts one engine for each process."""
    yield
    SQLAlchemyInstrumentor().uninstrument()
