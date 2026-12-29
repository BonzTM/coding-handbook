# Project-specific values for the shared Makefile.
GENERATED := internal/db/sqlcgen
GENERATE = $(TOOL) sqlc generate

BASE ?= origin/main

.PHONY: api-breaking integration
api-breaking: ## Fail on a breaking change to the OpenAPI document since BASE.
	@git rev-parse --verify --quiet $(BASE) >/dev/null || { echo "unknown revision $(BASE)"; exit 1; }; \
	if ! git cat-file -e $(BASE):./api/openapi.yaml 2>/dev/null; then echo "$(BASE) has no contract"; exit 0; fi; \
	$(TOOL) oasdiff breaking --fail-on ERR <(git show $(BASE):./api/openapi.yaml) api/openapi.yaml

integration: ## Run the tests that need TEST_DATABASE_URL.
	go test -race -count=1 -tags=integration ./...
