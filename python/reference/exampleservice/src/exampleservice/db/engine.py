"""Engine, sessions and the transaction boundary."""

import ssl
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager

from sqlalchemy import URL, make_url, text
from sqlalchemy.exc import InterfaceError, OperationalError
from sqlalchemy.exc import TimeoutError as PoolTimeoutError
from sqlalchemy.ext.asyncio import (
    AsyncEngine,
    AsyncSession,
    async_sessionmaker,
    create_async_engine,
)

from exampleservice.config import VERIFIED_TLS
from exampleservice.core.errors import DependencyUnavailableError

_CONNECT_TIMEOUT_SECONDS = 3
_COMMAND_TIMEOUT_SECONDS = 5
_SERVER_SETTINGS = {
    "statement_timeout": "4000",
    "idle_in_transaction_session_timeout": "10000",
}

type Sessions = async_sessionmaker[AsyncSession]


def driver_options(database_url: str) -> tuple[URL, dict[str, object]]:
    """Translate the suite-wide DATABASE_URL into a driver URL and its TLS option.

    asyncpg names the option `ssl`. Its own `verify-full` reads only ~/.postgresql/root.crt,
    which a container does not have, so the trust store is chosen here: `sslrootcert`, or
    the certificates of the operating system.
    """
    url = make_url(database_url).set(drivername="postgresql+asyncpg")
    mode, root = url.query.get("sslmode"), url.query.get("sslrootcert")
    url = url.difference_update_query(["sslmode", "sslrootcert"])
    if mode is None:
        return url, {}
    if mode != VERIFIED_TLS:
        return url, {"ssl": mode}
    authority = root if isinstance(root, str) and root != "system" else None
    return url, {"ssl": ssl.create_default_context(cafile=authority)}


def create_engine(database_url: str, *, pool_size: int, application_name: str) -> AsyncEngine:
    """Create the engine without I/O. Every wait has a limit."""
    url, tls = driver_options(database_url)
    return create_async_engine(
        url,
        pool_size=pool_size,
        max_overflow=0,
        pool_timeout=_CONNECT_TIMEOUT_SECONDS,
        pool_pre_ping=True,
        hide_parameters=True,  # values can be personal data, and errors are logged
        connect_args={
            **tls,
            "timeout": _CONNECT_TIMEOUT_SECONDS,
            "command_timeout": _COMMAND_TIMEOUT_SECONDS,
            "server_settings": {**_SERVER_SETTINGS, "application_name": application_name},
        },
    )


def create_sessions(engine: AsyncEngine) -> Sessions:
    """Keep attributes loaded after commit. A lazy refresh would need I/O under asyncio."""
    return async_sessionmaker(engine, expire_on_commit=False)


@asynccontextmanager
async def transaction(sessions: Sessions) -> AsyncIterator[AsyncSession]:
    """Commit on success, roll back on failure or cancellation."""
    try:
        async with sessions.begin() as session:
            yield session
    except (OperationalError, InterfaceError, PoolTimeoutError, OSError) as error:
        raise DependencyUnavailableError("database") from error


async def ping(engine: AsyncEngine) -> None:
    """Prove that the database answers. Do not pass the engine of the requests."""
    async with engine.connect() as connection:
        await connection.execute(text("SELECT 1"))
