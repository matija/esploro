.PHONY: dev release verify

dev:
	cargo run -p esploro-app

release:
	bash build/release-all.sh

verify:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings
	cargo test --workspace --locked
