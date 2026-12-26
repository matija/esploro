.PHONY: dev release

dev:
	cargo run -p esploro-app

release:
	npm run release
