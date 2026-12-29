"""The claim of a write that a client can repeat."""

import hashlib
import json

from fastapi import Request
from pydantic import BaseModel

from exampleservice.core.identity import Principal
from exampleservice.core.models import IdempotencyClaim


def build_claim(
    request: Request, operation: str, key: str, caller: Principal, command: BaseModel | None = None
) -> IdempotencyClaim:
    """Hash the path values, the query and the body.

    With the body alone, one key on `/orders/2/copies` would return the answer of
    `/orders/1/copies`. The parsed command ignores key order and white space, which a retry
    can change.
    """
    values = {
        "path": sorted((name, str(value)) for name, value in request.path_params.items()),
        "query": sorted(request.query_params.multi_items()),
        "body": None if command is None else command.model_dump(mode="json", by_alias=True),
    }
    canonical = json.dumps(values, sort_keys=True, separators=(",", ":"))
    fingerprint = hashlib.sha256(canonical.encode()).hexdigest()
    return IdempotencyClaim(caller.tenant_id, caller.subject, operation, key, fingerprint)
