.DEFAULT_GOAL := help

CARGO ?= cargo
PNPM ?= pnpm
LEPTOSFMT ?= leptosfmt
WEB_DIR := apps/catalog-web
API_DIR := apps/catalog-api
WEB_PORT ?= 8080
LAB ?= 1
API ?= 1
API_VERSIONS ?= v1,v2
export API_ENABLED_VERSIONS = $(API_VERSIONS)
ifneq ($(origin API_VERSIONS),file)
 export CATALOG_BDD_API_VERSIONS = $(API_VERSIONS)
endif
WEB_RUN := bash "$(abspath $(WEB_DIR)/scripts/with-node.sh)"

.PHONY: help dev stop check test build fmt

help: ## Show daily development commands
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z0-9_-]+:.*## / {printf "  make %-8s %s\n", $$1, $$2}' Makefile
	@echo '  Options: LAB=0 disables learning pages; API=0 runs only web; WEB_PORT=8081 changes port.'

dev: ## Run API + lab web + CSS/source watchers in debug mode; Ctrl+C stops all
	cd $(WEB_DIR) && CARGO="$(CARGO)" $(WEB_RUN) $(PNPM) run dev $(if $(filter 1,$(LAB)),,--admin) $(if $(filter 0,$(API)),,--api) --port $(WEB_PORT)

stop: ## Stop the make dev session tracked for WEB_PORT (default 8080)
	cd $(WEB_DIR) && node scripts/stop-dev.mjs $(WEB_PORT)

check: ## Type-check API + WASM without release packaging
	$(CARGO) check --locked -p catalog-api --no-default-features --features "$(if $(filter 1,$(LAB)),sqlite postgres lab,sqlite postgres)"
	$(CARGO) check --locked --manifest-path $(WEB_DIR)/Cargo.toml --target wasm32-unknown-unknown $(if $(filter 1,$(LAB)),,--no-default-features)

test: ## Run Rust/API/Web tests and the full browser scenario suite
	$(CARGO) test --locked -p rust-simple
	$(CARGO) test --locked -p catalog-api --no-default-features --features sqlite,lab
	$(CARGO) test --locked -p catalog-api --no-default-features --features postgres,lab
	$(CARGO) test --locked -p catalog-api
	$(CARGO) test --locked --manifest-path $(WEB_DIR)/Cargo.toml
	$(MAKE) test-bdd

build: ## Build API + lab web for release
	$(CARGO) build --locked -p catalog-api --no-default-features --features sqlite,postgres --bin catalog-api --release
	cd $(WEB_DIR) && $(WEB_RUN) $(PNPM) run build

fmt: ## Format Rust and Leptos view code across both workspaces
	$(CARGO) fmt --all
	$(CARGO) fmt --manifest-path $(WEB_DIR)/Cargo.toml --all
	$(LEPTOSFMT) --config-file leptosfmt.toml --experimental-tailwind $(WEB_DIR)/src

# Keep specialized/previous commands available outside the daily workflow.
ifneq ($(origin DELAY),undefined)
export CATALOG_BDD_STEP_DELAY_MS = $(DELAY)
endif
include scripts/make/extra.mk
