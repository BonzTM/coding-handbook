# Project-specific values for the shared Makefile.
GENERATED := internal/db/sqlcgen
GENERATE = $(TOOL) sqlc generate

.PHONY: integration
integration: ## Run the tests that need TEST_DATABASE_URL.
	go test -race -count=1 -tags=integration ./...
