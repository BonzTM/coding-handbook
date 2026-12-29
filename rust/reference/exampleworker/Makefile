# Single verification entrypoint. Humans and CI run the same targets.
#
# Lint policy:       rust/quality/linting.md
# CI and releases:   rust/operations/ci-and-release.md
#
# `make verify` needs network access for crates and the advisory database. It
# never needs a database. `make test-db` runs the PostgreSQL tests.

SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := help

# Pinned tools live in the repository, so two checkouts never fight over one
# global version. Point TOOLS_DIR at a shared folder to reuse a build.
TOOLS_DIR ?= $(CURDIR)/.tools
CARGO_DENY_VERSION := 0.22.3
SQLX_CLI_VERSION := 0.9.1
CARGO_DENY := $(TOOLS_DIR)/cargo-deny-$(CARGO_DENY_VERSION)/bin/cargo-deny
SQLX := $(TOOLS_DIR)/sqlx-cli-$(SQLX_CLI_VERSION)/bin/cargo-sqlx
# `prepare` works only as a cargo subcommand, so put the tool on the path.
CARGO_SQLX = PATH="$(dir $(SQLX)):$$PATH" cargo sqlx

# Cargo turns every rustc, clippy, and cargo lint warning into an error.
export CARGO_BUILD_WARNINGS := deny
export RUSTDOCFLAGS := -D warnings

# The queries are checked in a new database, which is dropped afterward. A changed
# migration then cannot clash with an earlier run, and projects can share a server.
define prepare
@: $${DATABASE_URL:?set DATABASE_URL to a disposable PostgreSQL server}
url="$${DATABASE_URL%%\?*}"; \
export DATABASE_URL="$${url%/*}/sqlx_$$$$$${DATABASE_URL:$${#url}}"; \
trap '$(CARGO_SQLX) database drop -y' EXIT; \
$(CARGO_SQLX) database create; \
(cd crates/service && $(CARGO_SQLX) migrate run); \
$(CARGO_SQLX) prepare --workspace $(1) -- --all-targets --all-features
endef

.PHONY: help lock-check fmt fmt-check lint test doc deny build verify run test-db test-integration migration sqlx-prepare sqlx-check cover

help: ## Show this help.
	@grep -hE '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) \
		| awk 'BEGIN {FS = ":.*?## "} {printf "  \033[36m%-13s\033[0m %s\n", $$1, $$2}'

lock-check: ## Fail if Cargo.lock does not match the manifests.
	cargo metadata --locked --format-version 1 >/dev/null

fmt: ## Format all source in place.
	cargo fmt --all

fmt-check: ## Fail if any file is not formatted.
	cargo fmt --all --check

lint: ## Run clippy and Cargo's manifest lints on every target.
	cargo clippy --locked --workspace --all-targets --all-features

test: ## Run unit, integration, and documentation tests.
	cargo test --locked --workspace --all-features

doc: ## Build the documentation and fail on broken links.
	cargo doc --locked --workspace --all-features --no-deps

deny: $(CARGO_DENY) ## Check advisories, licenses, bans, and sources.
	$(CARGO_DENY) --locked --all-features check

build: ## Compile the binaries.
	cargo build --locked --workspace --all-features

verify: lock-check fmt-check lint test doc deny build ## Full ordered gate. Run before every push.
	@echo "verify: OK"

run: ## Run locally. Needs DATABASE_URL, NATS_URL, and one run of `migrate`.
	APP_ENV=development LOG_FORMAT=text SHUTDOWN_DRAIN_DELAY=1ms cargo run --locked

test-db: ## Run the PostgreSQL and NATS tests. Needs DATABASE_URL and NATS_URL.
	@: $${DATABASE_URL:?set DATABASE_URL to a disposable PostgreSQL server}
	@: $${NATS_URL:?set NATS_URL to a disposable NATS server with JetStream}
	cargo test --locked --workspace --all-features -- --ignored

test-integration: sqlx-check test-db ## Check the queries and the storage behavior. Needs DATABASE_URL and NATS_URL.

migration: $(SQLX) ## Create a migration: make migration NAME=add_colour
	@: $${NAME:?set NAME, for example NAME=add_colour}
	$(CARGO_SQLX) migrate add -r "$(NAME)" --source crates/service/migrations

sqlx-prepare: $(SQLX) ## Refresh .sqlx after a query or schema change. Needs DATABASE_URL.
	$(call prepare,)

sqlx-check: $(SQLX) ## Fail if .sqlx does not match the queries. Needs DATABASE_URL.
	$(call prepare,--check)

cover: ## Print coverage. Needs cargo-llvm-cov.
	cargo llvm-cov --locked --workspace --all-features

$(CARGO_DENY):
	CARGO_BUILD_WARNINGS=warn cargo install --locked cargo-deny --version $(CARGO_DENY_VERSION) \
		--root $(TOOLS_DIR)/cargo-deny-$(CARGO_DENY_VERSION)

$(SQLX):
	CARGO_BUILD_WARNINGS=warn cargo install --locked sqlx-cli --version $(SQLX_CLI_VERSION) \
		--no-default-features --features rustls,postgres \
		--root $(TOOLS_DIR)/sqlx-cli-$(SQLX_CLI_VERSION)
