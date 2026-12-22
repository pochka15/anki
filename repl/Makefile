# anki-repl: UI and one-shot commands for the anki backend. `make help` lists targets.
# Pass flags/commands with ARGS, e.g. `make start ARGS="--url http://host:8090"`.
# One-shot: `make start ARGS="ls"`.

ARGS ?=

.PHONY: help build start test lint fmt install

help:
	@echo "make start [ARGS=...]  UI, or a one-shot command (backend: ANKI_API or http://localhost:8090)"
	@echo "make test              unit tests (no network needed)"
	@echo "make lint              clippy + format check"
	@echo "make fmt               format the code"
	@echo "make build             release build"
	@echo "make install           install 'anki-repl' into ~/.cargo/bin"

build:
	cargo build --release

start:
	cargo run -q -- $(ARGS)

test:
	cargo test

lint:
	cargo clippy --all-targets -- -D warnings
	cargo fmt --check

fmt:
	cargo fmt

install:
	cargo install --path .
