"""Probe endpoints. The status code is the contract."""

from http import HTTPStatus
from typing import Protocol

from fastapi import APIRouter, Response


class Probes(Protocol):
    """Health behavior that the endpoints need."""

    def is_alive(self) -> bool:
        """Report process viability without a dependency call."""
        ...

    async def is_ready(self) -> bool:
        """Report whether to send traffic."""
        ...


def build_health_router(probes: Probes) -> APIRouter:
    """Build `/livez` and `/readyz`."""
    router = APIRouter(include_in_schema=False)

    @router.get("/livez")
    async def livez() -> Response:
        return _answer(probes.is_alive())

    @router.get("/readyz")
    async def readyz() -> Response:
        return _answer(await probes.is_ready())

    return router


def _answer(passed: bool) -> Response:
    return Response(status_code=HTTPStatus.OK if passed else HTTPStatus.SERVICE_UNAVAILABLE)
