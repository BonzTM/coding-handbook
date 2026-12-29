"""Failures that callers branch on."""


class OrderNotFoundError(Exception):
    """The order is absent, or another tenant owns it."""


class ForbiddenError(Exception):
    """The principal lacks the role that the operation needs."""


class InvalidTokenError(Exception):
    """The caller did not prove an identity."""


class IdempotencyInProgressError(Exception):
    """Another request with the same key has not finished."""


class IdempotencyMismatchError(Exception):
    """The key was already used for different input."""


class DependencyUnavailableError(Exception):
    """A required dependency cannot answer now."""
