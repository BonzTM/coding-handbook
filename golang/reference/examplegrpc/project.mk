# Project-specific values for the shared Makefile.
GENERATED := api

# The code generators come from the application module. Their version then
# always matches the protobuf and grpc runtimes that the service links.
PLUGINS := $(CURDIR)/.tools/bin
GENERATE = GOBIN=$(PLUGINS) go install tool \
	&& PATH="$(PLUGINS):$$PATH" $(TOOL) buf generate

BASE ?= origin/main

.PHONY: buf-lint api-breaking
lint: buf-lint

buf-lint: ## Lint the protobuf contracts.
	$(TOOL) buf lint

api-breaking: ## Fail on a breaking change to the protobuf contracts since BASE.
	@git rev-parse --verify --quiet $(BASE) >/dev/null || { echo "unknown revision $(BASE)"; exit 1; }; \
	if ! git cat-file -e $(BASE):./api 2>/dev/null; then echo "$(BASE) has no contract"; exit 0; fi; \
	git archive $(BASE) . | $(TOOL) buf breaking --against '-#format=tar'
