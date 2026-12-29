"""Migrations on real PostgreSQL."""

import asyncio
import shutil
from pathlib import Path

import pytest
from alembic import command
from alembic.config import Config
from alembic.script import ScriptDirectory
from sqlalchemy import text
from sqlalchemy.exc import DBAPIError
from sqlalchemy.ext.asyncio import AsyncEngine

from exampleservice.db.engine import create_engine

pytestmark = pytest.mark.integration


@pytest.mark.usefixtures("database_url")
def test_history_is_reversible_and_equals_the_metadata(alembic_config: Config) -> None:
    command.downgrade(alembic_config, "base")
    command.upgrade(alembic_config, "head")
    command.check(alembic_config)


_PROBE = """
from alembic import op

revision = "probe"
down_revision = "{head}"


def upgrade() -> None:
    op.execute("CREATE TABLE lock_probe (step text, seconds text)")
    op.execute(_record("before"))
    with op.get_context().autocommit_block():
        op.execute(_record("inside"))
    op.execute(_record("after"))


def downgrade() -> None:
    op.execute("DROP TABLE lock_probe")


def _record(step: str) -> str:
    return f"INSERT INTO lock_probe VALUES ('{{step}}', current_setting('lock_timeout'))"
"""


@pytest.mark.usefixtures("database_url")
def test_lock_timeout_survives_an_autocommit_block(
    alembic_config: Config, tmp_path: Path, database_url: str
) -> None:
    source = alembic_config.get_main_option("script_location")
    assert source is not None
    scripts = tmp_path / "alembic"
    shutil.copytree(source, scripts)
    head = ScriptDirectory(str(scripts)).get_current_head()
    (scripts / "versions" / "probe.py").write_text(_PROBE.format(head=head), encoding="utf-8")
    probe = Config()
    probe.set_main_option("script_location", str(scripts))

    command.upgrade(probe, "head")
    try:
        assert asyncio.run(_recorded_timeouts(database_url)) == {
            "before": "5s",
            "inside": "5s",
            "after": "5s",
        }
    finally:
        command.downgrade(probe, "-1")


async def _recorded_timeouts(url: str) -> dict[str, str]:
    engine = create_engine(url, pool_size=1, application_name="tests")
    async with engine.connect() as connection:
        rows = await connection.execute(text("SELECT step, seconds FROM lock_probe"))
        found = {row.step: row.seconds for row in rows}
    await engine.dispose()
    return found


@pytest.mark.asyncio
async def test_application_user_cannot_change_the_schema(engine: AsyncEngine) -> None:
    for statement in ("CREATE TABLE extra (id int)", "ALTER TABLE orders ADD COLUMN extra int"):
        with pytest.raises(DBAPIError) as refused:
            async with engine.begin() as connection:
                await connection.execute(text(statement))
        assert getattr(refused.value.orig, "sqlstate", None) == "42501"  # insufficient privilege
