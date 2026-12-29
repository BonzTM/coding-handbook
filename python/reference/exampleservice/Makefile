# Makefile - single canonical verification entrypoint.

SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

PIP_AUDIT_VERSION := 2.10.1

.PHONY: help lock-check sync format format-check fmt fmt-check lint imports types test test-integration audit openapi verify run

help: ## Show this help.
	@grep -hE '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) \
		| sort \
		| awk 'BEGIN {FS = ":.*?## "} {printf "  \033[36m%-18s\033[0m %s\n", $$1, $$2}'

lock-check: ## Fail when uv.lock disagrees with pyproject.toml.
	uv lock --check

sync: ## Install the committed graph without resolving or rewriting it.
	uv sync --frozen

format: ## Format Python source in place.
	uv run ruff format .

format-check: ## Fail when Python source is not formatted.
	uv run ruff format --check .

fmt: format ## Alias for format.

fmt-check: format-check ## Alias for format-check.

lint: ## Run curated Ruff correctness and security policy.
	uv run ruff check .

imports: ## Enforce architectural import contracts.
	uv run lint-imports

types: ## Run strict mypy.
	uv run mypy .

test: ## Run the offline suite and enforce the coverage floor.
	uv run pytest --cov --cov-report=term-missing --cov-report=xml

test-integration: ## Run tests against real dependencies in Docker.
	uv run pytest -m integration

audit: ## Audit every locked package, without the audit tool's own dependencies.
	uv export --frozen --no-emit-project --quiet --output-file .audit-requirements.txt
	uvx pip-audit==$(PIP_AUDIT_VERSION) --disable-pip --require-hashes --requirement .audit-requirements.txt

openapi: ## Write api/openapi.json from the code.
	uv run python -m tests.openapi

verify: lock-check sync format-check lint imports types test audit ## Full ordered safety gate.
	@echo "verify: OK"

run: ## Run the service with the variables from .env.
	uv run --env-file .env exampleservice
