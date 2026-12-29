"""Who calls, for which tenant, with which roles."""

from dataclasses import dataclass
from typing import NewType

TenantId = NewType("TenantId", str)


@dataclass(frozen=True, slots=True)
class Principal:
    """One authenticated caller."""

    subject: str
    tenant_id: TenantId
    roles: frozenset[str]

    def __post_init__(self) -> None:
        if not self.subject or not self.tenant_id:
            raise ValueError("a principal needs a subject and a tenant")
