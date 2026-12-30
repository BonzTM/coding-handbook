# The verification gate. People and CI run the same targets.
#
# This file is identical in every project. Put project-specific values and
# targets in project.mk:
#   APP        command under cmd/ that `make run` starts
#   GENERATED  directory that holds generated code
#   GENERATE   command that rebuilds it
#
# Lint policy: <HANDBOOK_URL>/quality/linting.md
# CI and release: <HANDBOOK_URL>/operations/ci-and-release.md

SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

# -modfile does not work in workspace mode.
export GOWORK := off

# Tools have their own module, so a tool upgrade cannot change the application.
TOOL := go tool -modfile=tools/go.mod

APP ?= $(notdir $(firstword $(wildcard cmd/*)))
-include project.mk

.PHONY: help tidy tidy-check fmt fmt-check gen gen-check lint boundary-check vet test race cover vuln build run verify

help: ## Show this help.
	@grep -hE '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) \
		| sort \
		| awk 'BEGIN {FS = ":.*?## "} {printf "  \033[36m%-15s\033[0m %s\n", $$1, $$2}'

tidy: ## Update go.mod and go.sum.
	go mod tidy
	go mod verify

tidy-check: ## Fail if go mod tidy would change a file.
	go mod tidy -diff
	go mod verify

fmt: ## Format all Go source.
	$(TOOL) golangci-lint fmt

fmt-check: ## Fail if a file is not formatted or the formatter fails.
	@out="$$($(TOOL) golangci-lint fmt --diff)" || { echo "$$out"; exit 1; }; \
	if [ -n "$$out" ]; then echo "$$out"; echo "not formatted; run: make fmt"; exit 1; fi

gen: ## Rebuild generated code.
	$(GENERATE)

gen-check: ## Rebuild generated code and fail if it was stale.
	@if [ -z "$(GENERATED)" ]; then exit 0; fi; \
	sums() { find $(GENERATED) -type f -exec sha256sum {} + | sort; }; \
	before="$$(sums)"; \
	$(MAKE) --no-print-directory gen; \
	if [ "$$before" != "$$(sums)" ]; then echo "generated code was stale; commit the new files in $(GENERATED)"; exit 1; fi

lint: ## Run golangci-lint.
	$(TOOL) golangci-lint run

boundary-check: ## Prove that the import rules reject every import of the probes.
	@probes="$$(find internal -path "*/boundaryprobe/*.go" 2>/dev/null || true)"; \
	if [ -z "$$probes" ]; then echo "no boundary probe; nothing to prove"; exit 0; fi; \
	planted="$$(cat $$probes | grep -c '^	_ "')"; \
	out="$$($(TOOL) golangci-lint run --build-tags boundaryprobe --enable-only depguard \
		--max-issues-per-linter 0 --max-same-issues 0 ./internal/... 2>&1)" || true; \
	found="$$(grep '(depguard)' <<<"$$out" | grep -oE '^[^ ]*boundaryprobe/[^:]+:[0-9]+' | sort -u | wc -l)" || true; \
	if [ "$$planted" != "$$found" ]; then \
		echo "$$out"; echo "the import rules rejected $$found of $$planted forbidden imports"; exit 1; \
	fi

vet: ## Run go vet.
	go vet ./...

test: ## Run all tests.
	go test ./...

race: ## Run all tests with the race detector.
	go test -race ./...

cover: ## Write cover.out and print the total.
	go test -covermode=atomic -coverprofile=cover.out ./...
	go tool cover -func=cover.out | grep '^total:'

# A distribution can add a suffix to the Go version, such as go1.27.5-X:nodwarf5.
# govulncheck does not understand it, skips the standard library and reports success.
vuln: ## Report known vulnerabilities in reachable code.
	@version="$$(go env GOVERSION | cut -d- -f1)"; \
	if ! [[ "$$version" =~ ^go1\.[0-9]+(\.[0-9]+|rc[0-9]+)?$$ ]]; then \
		echo "cannot check the standard library of Go version $$version"; exit 1; fi; \
	echo "govulncheck with the standard library of $$version"; \
	GOVERSION="$$version" $(TOOL) govulncheck ./...

build: ## Compile all packages without cgo.
	CGO_ENABLED=0 go build ./...

run: ## Run the application locally with the settings from .env.
	set -a; if [ -f .env ]; then . ./.env; fi; set +a; go run ./cmd/$(APP)

verify: tidy-check fmt-check gen-check lint boundary-check vet test race vuln build ## Run the full gate.
	@echo "verify: OK"
