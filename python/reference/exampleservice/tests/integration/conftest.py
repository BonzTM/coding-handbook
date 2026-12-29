"""One migrated PostgreSQL container for the suite, clean tables for each test."""

import re
from collections.abc import AsyncIterator, Iterator
from pathlib import Path

import pytest
import pytest_asyncio
from alembic import command
from alembic.config import Config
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


@pytest.fixture(scope="session")
def database_url(postgres: PostgresContainer, alembic_config: Config) -> Iterator[str]:
    """Apply every migration. Keep the settings of a migration job for the suite."""
    url: str = postgres.get_connection_url()
    with pytest.MonkeyPatch.context() as environment:
        environment.setenv("APP_ENV", "test")
        environment.setenv("DATABASE_URL", url)
        command.upgrade(alembic_config, "head")
        yield url


@pytest_asyncio.fixture
async def engine(database_url: str) -> AsyncIterator[AsyncEngine]:
    """Return an engine over empty tables."""
    engine = create_engine(database_url, pool_size=5, application_name="tests")
    async with engine.begin() as connection:
        await connection.execute(text("TRUNCATE orders, idempotency_records"))
    yield engine
    await engine.dispose()


@pytest.fixture
def sessions(engine: AsyncEngine) -> Sessions:
    """Return the production session factory."""
    return create_sessions(engine)
