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
	$(TOOL) buf breaking --against "$$(git rev-parse --show-toplevel)/.git#ref=$(BASE),subdir=$$(git rev-parse --show-prefix)"
