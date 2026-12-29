"""Bounded response reading for every outbound HTTP client."""

import httpx2


class ResponseTooLargeError(Exception):
    """The dependency sent more than the client accepts."""


async def get_bounded(client: httpx2.AsyncClient, url: str, *, max_bytes: int) -> httpx2.Response:
    """GET one resource and stop reading when the decoded body passes the limit."""
    async with client.stream("GET", url) as response:
        body = bytearray()
        async for chunk in response.aiter_bytes():
            body += chunk
            if len(body) > max_bytes:
                raise ResponseTooLargeError
    retry_after = response.headers.get("retry-after")
    return httpx2.Response(
        response.status_code,
        headers={"retry-after": retry_after} if retry_after else None,
        content=bytes(body),
        request=response.request,
    )
