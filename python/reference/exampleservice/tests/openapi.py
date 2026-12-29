"""Write or compare the published OpenAPI document: `make openapi`."""

import json
from pathlib import Path

from pydantic import HttpUrl, SecretStr

from exampleservice.api.http.problems import MEDIA_TYPE
from exampleservice.config import Settings
from exampleservice.lifecycle import Lifecycle
from exampleservice.main import create_app

DOCUMENT = Path(__file__).parent.parent / "api" / "openapi.json"


def render() -> str:
    """Describe the real application."""
    settings = Settings(
        app_env="test",
        auth_enabled=False,
        database_url=SecretStr("postgresql://app@database.invalid/app"),
        catalog_base_url=HttpUrl("https://catalog.example.com"),
        catalog_api_key=SecretStr("unused"),
    )
    document = create_app(settings, Lifecycle()).openapi()
    for operations in document["paths"].values():
        for operation in operations.values():
            # FastAPI can only attach a response model to application/json.
            content = operation["responses"]["default"]["content"]
            content[MEDIA_TYPE] = content.pop("application/json")
    return json.dumps(document, indent=2, ensure_ascii=False) + "\n"


if __name__ == "__main__":
    DOCUMENT.write_text(render(), encoding="utf-8")
