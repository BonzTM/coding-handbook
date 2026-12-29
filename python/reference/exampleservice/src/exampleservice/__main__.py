"""Thin process entrypoint."""

import sys

from pydantic import ValidationError

from exampleservice.config import describe_errors, load_settings
from exampleservice.lifecycle import Lifecycle
from exampleservice.main import create_app
from exampleservice.server import build_server
from exampleservice.telemetry.logging import configure_logging


def main() -> None:
    """Validate settings, configure logging, and serve until a stop signal."""
    try:
        settings = load_settings()
    except ValidationError as error:
        sys.exit("invalid configuration\n" + "\n".join(describe_errors(error)))
    configure_logging(settings)
    lifecycle = Lifecycle()
    build_server(create_app(settings, lifecycle), settings, lifecycle).run()


if __name__ == "__main__":
    main()
