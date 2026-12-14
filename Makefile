.PHONY: fmt lint test check run

fmt:
	cargo fmt --all

lint:
	cargo clippy --all-targets -- -D warnings

test:
	cargo test --all-targets

# Everything CI runs: formatting, lints and tests.
check:
	cargo fmt --all -- --check
	$(MAKE) lint
	$(MAKE) test

run:
	cargo run --release -- $(ROM)
