WASM_TARGET := wasm32-unknown-unknown
WASM_FEATURES := wasm-web
WEB_BINDINGS := ../bindings/wasm_bindgen/web
CARGO_TARGET_DIR ?= $(abspath ../../target)
WASM := $(CARGO_TARGET_DIR)/$(WASM_TARGET)/debug/livesplit_core.wasm

.PHONY: docs bindings install-wasm-bindgen

docs: bindings
	npm ci
	npx --no-install typedoc --name "LiveSplit Core" --out ../../docs $(WEB_BINDINGS)/index.ts

bindings:
	@(cd ../bind_gen && cargo run -- --features $(WASM_FEATURES))
	cargo rustc -p livesplit-core-capi --crate-type cdylib --target $(WASM_TARGET) --features $(WASM_FEATURES) --target-dir "$(CARGO_TARGET_DIR)"
	wasm-bindgen --target web "$(WASM)" --out-dir $(WEB_BINDINGS)

install-wasm-bindgen:
	@version=$$(cargo tree -p livesplit-core-capi --target $(WASM_TARGET) --features $(WASM_FEATURES) -i wasm-bindgen --depth 0 --prefix none | sed -n 's/^wasm-bindgen v//p'); \
	test -n "$$version" && cargo install wasm-bindgen-cli --version "=$$version" --locked
