"""Run migrations with the application's own metadata and URL translation."""

import asyncio

from alembic import context
from sqlalchemy import Connection
from sqlalchemy.ext.asyncio import create_async_engine
from sqlalchemy.pool import NullPool

from exampleservice.config import load_database_settings
from exampleservice.db.engine import driver_options
from exampleservice.db.tables import Base

# A blocked migration must fail, not queue all traffic behind it. This is a setting of the
# session, because an autocommit block ends the transaction and its `SET LOCAL`.
_SESSION = {"lock_timeout": "5s"}


def _run(connection: Connection) -> None:
    context.configure(connection=connection, target_metadata=Base.metadata)
    with context.begin_transaction():
        context.run_migrations()


async def _migrate() -> None:
    url, tls = driver_options(load_database_settings().database_url.get_secret_value())
    engine = create_async_engine(
        url, connect_args={**tls, "server_settings": _SESSION}, poolclass=NullPool
    )
    async with engine.connect() as connection:
        await connection.run_sync(_run)
    await engine.dispose()


if context.is_offline_mode():
    context.configure(dialect_name="postgresql", target_metadata=Base.metadata, literal_binds=True)
    with context.begin_transaction():
        context.run_migrations()
else:
    asyncio.run(_migrate())
