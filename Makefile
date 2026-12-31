DOTNET ?= dotnet
REMAN ?= reman
REMAN_FLAGS ?=

OP_LINT_ROOT ?= ../op-lint
export OP_LINT_ROOT

.PHONY: all
all: lint test

.PHONY: install-tools
install-tools:
	cargo install --locked $$(sed -n '/^\[cargo\]$$/,/^\[/s/^\([a-z-]*\) = "\(.*\)"$$/\1@\2/p' tools.toml)
	$(REMAN) workers install
	git config diff.typeport-history.textconv "typeport show"

.PHONY: install
install:
	$(REMAN) install $(REMAN_FLAGS)

.PHONY: install-toolchain
install-toolchain:
	$(REMAN) run generate --task toolchain $(REMAN_FLAGS)

.PHONY: generate
generate:
	$(REMAN) generate $(REMAN_FLAGS)

.PHONY: check
check:
	$(REMAN) check

.PHONY: lint
lint:
	$(REMAN) lint $(REMAN_FLAGS)

.PHONY: lint-op
lint-op:
	$(REMAN) lint --task op-lint $(REMAN_FLAGS)

.PHONY: lint-rust
lint-rust:
	$(REMAN) lint --language rust $(REMAN_FLAGS)

.PHONY: lint-ts
lint-ts:
	$(REMAN) lint --language typescript $(REMAN_FLAGS)

.PHONY: lint-cs
lint-cs:
	$(REMAN) lint --language dotnet $(REMAN_FLAGS)

.PHONY: format
format:
	$(REMAN) format $(REMAN_FLAGS)

.PHONY: format-rust
format-rust:
	$(REMAN) format --language rust $(REMAN_FLAGS)

.PHONY: format-ts
format-ts:
	$(REMAN) format --language typescript $(REMAN_FLAGS)

.PHONY: format-cs
format-cs:
	$(REMAN) format --language dotnet $(REMAN_FLAGS)

.PHONY: test
test:
	$(REMAN) test unit integration $(REMAN_FLAGS)

.PHONY: test-unit
test-unit:
	$(REMAN) test unit $(REMAN_FLAGS)

.PHONY: test-unit-rust
test-unit-rust:
	$(REMAN) test unit --language rust $(REMAN_FLAGS)

.PHONY: test-unit-ts
test-unit-ts:
	$(REMAN) test unit --language typescript $(REMAN_FLAGS)

.PHONY: test-unit-dotnet
test-unit-dotnet:
	$(REMAN) test unit --language dotnet $(REMAN_FLAGS)

.PHONY: test-integration
test-integration:
	$(REMAN) test integration $(REMAN_FLAGS)

.PHONY: test-integration-rust
test-integration-rust:
	$(REMAN) test integration --language rust $(REMAN_FLAGS)

.PHONY: test-integration-ts
test-integration-ts:
	$(REMAN) test integration --language typescript $(REMAN_FLAGS)

.PHONY: test-game
test-game:
	$(REMAN) test game $(REMAN_FLAGS)

.PHONY: setup-wizard
setup-wizard:
	cargo run --manifest-path apps/rs/Cargo.toml -p greyhack-setup-wizard

.PHONY: help
help:
	@echo "Targets (each runs reman, from make install-tools; REMAN_FLAGS=--since, --dry-run, --no-fail-fast):"
	@echo "  all                    - lint, then test (default)"
	@echo "  install-tools          - install reman, typeport and reman's workers; configure text diffs for typeport history"
	@echo "  install                - pnpm install in every TypeScript workspace, dotnet tool restore"
	@echo "  install-toolchain      - build the programs and install them in the toolchain store as dev/<branch>; TOOLCHAIN_PROFILE=debug: debug build"
	@echo "  generate               - rewrite generated Rust, TypeScript, C#, TextMate and GreyScript files, then rebuild what reads them"
	@echo "  check                  - files agree with each other; every project changed since its last release has a change file"
	@echo "  lint                   - lint-op, lint-rust, lint-ts, lint-cs, schema and protocol histories, dependency versions; checking only"
	@echo "  lint-op                - op-lint: names, structure, padding ($(OP_LINT_ROOT))"
	@echo "  lint-rust              - rustfmt --check (nightly) and clippy -D warnings, every Cargo workspace"
	@echo "  lint-ts                - ESLint and Prettier --check, every TypeScript workspace"
	@echo "  lint-cs                - CSharpier check"
	@echo "  format                 - format-rust, format-ts and format-cs: the formatters' fixes"
	@echo "  format-rust            - rustfmt (nightly), then op-lint padding --fix"
	@echo "  format-ts              - ESLint --fix, then Prettier"
	@echo "  format-cs              - CSharpier format"
	@echo "  test                   - test-unit, then test-integration"
	@echo "  test-unit              - Rust src/ and doc tests, the TypeScript workspaces' tests, the .NET test projects"
	@echo "  test-integration       - Rust tests/, wasm and proxy tests; the editor extension in VS Code"
	@echo "  test-game              - tests in copies of Grey Hack under target/, cloned from GREY_HACK_PATH"
	@echo "  setup-wizard           - open the setup wizard's window"
