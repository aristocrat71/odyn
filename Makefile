# The common commands of Odyn. `make` alone lists them.

.DEFAULT_GOAL := help
.PHONY: help install dev build web cli check lint fmt fmt-check test test-web test-rust \
	verify cross model fixtures speech clean

MODEL ?= moonshine

help: ## List the commands
	@awk 'BEGIN {FS = ":.*## "} /^[a-z-]+:.*## / {printf "  make %-10s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

install: ## Install the page's packages
	bun install

dev: ## Run the app with live reload
	bun run tauri dev

build: ## Build the release app bundle, with odyn-cli in it
	bun run tauri build

web: ## Build the page only
	bun run build

cli: ## Build odyn-cli, the program that Claude Code's hooks run
	bun scripts/build-cli.js

check: ## Type-check the page
	bun run check

lint: ## Run clippy on every crate
	cargo clippy --workspace --all-targets

fmt: ## Format the Rust code
	cargo fmt --all

fmt-check: ## Fail when the Rust code is not formatted
	cargo fmt --all --check

test-web: ## Run the page's tests
	bun test

test-rust: ## Run the tests of every crate
	cargo test --workspace

test: test-web test-rust ## Run all tests

verify: fmt-check lint check test web ## Run every local check before a commit or a pull request

cross: ## Build and test on Linux in Docker, and compile the Windows code
	scripts/cross-check.sh

model: ## Download a speech model: make model MODEL=parakeet (moonshine, parakeet or all)
	scripts/fetch-model.sh $(MODEL)

fixtures: ## Make the synthetic voice recordings for the speech tests (macOS)
	scripts/speech-fixtures.sh

speech: ## Compare the speech models on the recordings (macOS)
	scripts/speech-compare.sh

clean: ## Remove the Rust build and the built page
	cargo clean
	rm -rf build .svelte-kit
