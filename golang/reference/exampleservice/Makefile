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

boundary-check: ## Prove that the import boundary rule rejects a violation.
	@if [ ! -d internal/core ]; then echo "no internal/core; nothing to protect"; exit 0; fi; \
	if out="$$($(TOOL) golangci-lint run --build-tags boundaryprobe --enable-only depguard ./internal/core/... 2>&1)"; then \
		echo "the boundary rule accepted internal/core/boundary_probe.go"; exit 1; \
	fi; \
	grep -q 'boundary_probe.go.*(depguard)' <<<"$$out" || { echo "$$out"; exit 1; }

vet: ## Run go vet.
	go vet ./...

test: ## Run all tests.
	go test ./...

race: ## Run all tests with the race detector.
	go test -race ./...

cover: ## Write cover.out and print the total.
	go test -covermode=atomic -coverprofile=cover.out ./...
	go tool cover -func=cover.out | grep '^total:'

vuln: ## Report known vulnerabilities in reachable code.
	$(TOOL) govulncheck ./...

build: ## Compile all packages without cgo.
	CGO_ENABLED=0 go build ./...

run: ## Run the application locally with the settings from .env.
	set -a; if [ -f .env ]; then . ./.env; fi; set +a; go run ./cmd/$(APP)

verify: tidy-check fmt-check gen-check lint boundary-check vet test race vuln build ## Run the full gate.
	@echo "verify: OK"
