run:
	cargo run -p mycorust

clean:
	cargo clean

build:
	cargo build --workspace

run-release:
	cargo run --release -p mycorust

run-headless:
	cargo run -p mycorust --no-default-features -- --headless

run-headless-release:
	cargo run --release -p mycorust --no-default-features -- --headless

clean-release:
	cargo clean --release

fmt:
	cargo fmt --all

clippy:
	cargo clippy --workspace --all-targets -- -D warnings

test:
	cargo test --workspace

bench:
	cargo run --release -p mycorust-core --example bench

# The engine for the page in web/. Asks rustup for the compiler, as the wasm
# target is a rustup component: rustup target add wasm32-unknown-unknown
.PHONY: web
web:
	RUSTC="$$(rustup which rustc)" "$$(rustup which cargo)" build -p mycorust-wasm --release --target wasm32-unknown-unknown
	cp target/wasm32-unknown-unknown/release/mycorust_wasm.wasm web/mycorust.wasm
