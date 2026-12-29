# Project-specific values for the shared Makefile.
GENERATED := internal/db/sqlcgen
GENERATE = $(TOOL) sqlc generate

.PHONY: api-breaking
api-breaking: ## Fail on a breaking change to the OpenAPI document since BASE.
	$(TOOL) oasdiff breaking --fail-on ERR $(BASE):api/openapi.yaml api/openapi.yaml

BASE ?= origin/main
