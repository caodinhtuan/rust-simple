# Standalone API, browser BDD, database and quality workflows.

# This file is normally included by the repository Makefile. Resolve defaults
# here as well so IDE Make configurations can invoke this file directly.
_EXTRA_MAKE_DIR := $(patsubst %/,%,$(dir $(abspath $(lastword $(MAKEFILE_LIST)))))
_RUST_SIMPLE_ROOT := $(abspath $(_EXTRA_MAKE_DIR)/../..)
WEB_DIR ?= $(_RUST_SIMPLE_ROOT)/apps/catalog-web
API_DIR ?= $(_RUST_SIMPLE_ROOT)/apps/catalog-api
CARGO ?= cargo
PNPM ?= pnpm
WEB_RUN ?= bash "$(WEB_DIR)/scripts/with-node.sh"

.PHONY: sonar pre-push hooks-install api test-v2-db test-bdd test-bdd-headed db-reset db-reset-v1 db-seed db-seed-v1

sonar: ## Generate multi-language coverage and Clippy reports, scan SonarQube and wait for Quality Gate
	python3 scripts/sonar.py scan

pre-push: ## Run checks, tests and SonarQube Quality Gate
	python3 scripts/sonar.py check

hooks-install: ## Enable repository pre-push checks for this checkout
	@test -z "$$(git config --get core.hooksPath)" || test "$$(git config --get core.hooksPath)" = .githooks || { echo 'Existing core.hooksPath found; integrate .githooks/pre-push manually.' >&2; exit 1; }
	@test ! -f .git/hooks/pre-push || { echo 'Existing .git/hooks/pre-push found; integrate it manually first.' >&2; exit 1; }
	chmod +x .githooks/pre-push
	git config --local core.hooksPath .githooks

api: ## Run only the API; use API_VERSIONS=v1 or v2 to select a backend
	cd $(API_DIR) && $(CARGO) run --locked --no-default-features --features sqlite,postgres,lab --bin catalog-api

test-v2-db: ## Run PostgreSQL integration tests (requires disposable test DB URL)
	@test -n "$$CATALOG_V2_TEST_DATABASE_URL" || { echo "Set CATALOG_V2_TEST_DATABASE_URL to a disposable PostgreSQL database URL" >&2; exit 1; }
	$(CARGO) test --locked -p catalog-api --no-default-features --features postgres --tests -- --ignored

test-bdd: ## Run isolated browser tests; optional FEATURE=products GROUP=orders DELAY=1000
	bash "$(abspath $(WEB_DIR)/scripts/test-bdd-platform.sh)" $(if $(FEATURE),--input "tests/features/$(FEATURE).feature") $(if $(GROUP),--group "$(GROUP)")

test-bdd-headed: export CATALOG_BDD_HEADED = 1
# The Xephyr wrapper is an X11 Linux safeguard; other desktop OSes show Chrome directly.
ifeq ($(shell uname -s),Linux)
test-bdd-headed: export CATALOG_BDD_XEPHYR = 1
endif
test-bdd-headed: ## Run headed browser tests (Xephyr on Linux); optional FEATURE/GROUP/DELAY
	bash "$(abspath $(WEB_DIR)/scripts/test-bdd-platform.sh)" $(if $(FEATURE),--input "tests/features/$(FEATURE).feature") $(if $(GROUP),--group "$(GROUP)")

db-reset: ## Preview PostgreSQL data reset; CONFIRM=yes deletes Catalog data and resets IDs
	$(CARGO) run --locked -p catalog-api --no-default-features --features postgres --bin reset_data -- $(if $(filter yes,$(CONFIRM)),--yes,)

db-reset-v1: ## Preview SQLite data reset; CONFIRM=yes executes reset
	$(CARGO) run --locked -p catalog-api --no-default-features --features sqlite --bin reset_data -- $(if $(filter yes,$(CONFIRM)),--yes,)

db-seed: ## Seed PostgreSQL demo data (idempotent; does not reset data)
	$(CARGO) run --locked -p catalog-api --no-default-features --features postgres --bin seed_demo

db-seed-v1: ## Seed SQLite demo data (idempotent; does not reset data)
	$(CARGO) run --locked -p catalog-api --no-default-features --features sqlite --bin seed_demo

