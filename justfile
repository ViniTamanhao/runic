default:
    just --list

build:
    cargo build --workspace --locked

run *args:
    cargo run --locked -p runic-app -- {{args}}

[positional-arguments]
sandbox *args:
    python scripts/sandbox.py "$@"

example *args:
    cargo run --locked -p runic-edit --example embed -- {{args}}

fmt:
    cargo fmt --all
    cargo fmt --manifest-path examples/external/Cargo.toml

format-check:
    cargo fmt --all -- --check
    cargo fmt --manifest-path examples/external/Cargo.toml -- --check

lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

lint-engine:
    cargo clippy --locked --all-targets -p runic-markdown -p runic-edit -- -D warnings

check-target:
    cargo check --locked --workspace --all-targets

test-release:
    cargo test --release --locked --workspace

test:
    cargo test --workspace --locked

pins:
    python scripts/check_pins.py

smoke:
    python scripts/smoke.py

check: pins format-check lint build test smoke

release:
    cargo build --release --locked -p runic-app

package: pins release
    python scripts/package.py

verify-package:
    python scripts/verify_package.py

external-build:
    cargo build --locked --manifest-path examples/external/Cargo.toml

external *args:
    cargo run --locked --manifest-path examples/external/Cargo.toml -- {{args}}

integration:
    cargo test --locked -p runic-edit -p runic-markdown
    cargo clippy --locked --manifest-path examples/external/Cargo.toml --all-targets -- -D warnings
    cargo test --locked --manifest-path examples/external/Cargo.toml
    python scripts/external.py
    python scripts/test_encoding.py

docs:
    env RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps -p runic-edit -p runic-markdown

profile:
    python scripts/profile.py
