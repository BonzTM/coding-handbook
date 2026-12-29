"""Migrations on real PostgreSQL."""

import pytest
from alembic import command
from alembic.config import Config

pytestmark = pytest.mark.integration


@pytest.mark.usefixtures("database_url")
def test_history_is_reversible_and_equals_the_metadata(alembic_config: Config) -> None:
    command.downgrade(alembic_config, "base")
    command.upgrade(alembic_config, "head")
    command.check(alembic_config)
