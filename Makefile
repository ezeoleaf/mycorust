run:
	cargo run -p mycorust

clean:
	cargo clean

build:
	cargo build --workspace

run-release:
	cargo run --release -p mycorust

# The Tokyo rail experiment: the mycelium joins the towns of the Kantō plain
run-tokyo:
	cargo run --release -p mycorust -- --scenario tokyo

# The same on a map of your own: a map file or a picture (see maps/README.md)
#   make run-map MAP=maps/island.png
MAP ?= maps/island.yaml
run-map:
	cargo run --release -p mycorust -- --scenario $(MAP)

# Lichens instead of a mycelium, on a boulder made for them
run-lichen:
	cargo run --release -p mycorust -- --lichen

# The same on the land of a map, where every town and farm dirties the air
#   make run-lichen-map MAP=tokyo
run-lichen-map:
	cargo run --release -p mycorust -- --lichen $(MAP)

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
	cargo run --release -p mycorust-mycelium --example bench

# The eight lichen experiments, one after the other (see IDEAS.md)
lichen-ideas:
	for idea in wetdry territory air dating partners soil recovery farms; do \
		cargo run --release -p lichen-$$idea || exit 1; \
	done

# The five cordyceps experiments, one after the other (see IDEAS.md)
cordyceps-ideas:
	for idea in graveyards home height chronic hyper; do \
		cargo run --release -p cordyceps-$$idea || exit 1; \
	done

# An ant colony with cordyceps in it, instead of a mycelium
run-cordyceps:
	cargo run --release -p mycorust -- --cordyceps

# The engines for the gardens in web/. Asks rustup for the compiler, as the wasm
# target is a rustup component: rustup target add wasm32-unknown-unknown
.PHONY: web
web:
	RUSTC="$$(rustup which rustc)" "$$(rustup which cargo)" build -p mycorust-wasm --release --target wasm32-unknown-unknown
	cp target/wasm32-unknown-unknown/release/mycorust_wasm.wasm web/mycorust.wasm
