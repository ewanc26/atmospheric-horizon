#!/usr/bin/env bash
# Run every host and WASI check for the Pumpkin plugin.
#
# Homebrew's cargo/rustc can shadow the rustup shims on developer machines.
# Select the toolchain pinned by rust-toolchain.toml explicitly and pass its
# rustc through, so the wasm32-wasip2 sysroot matches the one used to build
# the component.
set -euo pipefail

repo_root="$(git rev-parse --show-toplevel)"
cd "$repo_root"

toolchain="$(rustup show active-toolchain | awk '{print $1}')"
rustc_path="$(rustup which rustc)"
rustdoc_path="$(rustup which rustdoc)"
toolchain_bin="$(dirname "$rustc_path")"
# rustup run executes the right cargo but does not prepend the toolchain's bin
# directory, so cargo-clippy/clippy-driver/rustdoc would still come from PATH.
export PATH="$toolchain_bin:$PATH"
manifest="crates/atmospheric-pumpkin/Cargo.toml"

rustup target add --toolchain "$toolchain" wasm32-wasip2 >/dev/null

rustup run "$toolchain" cargo fmt --manifest-path "$manifest" -- --check
RUSTC="$rustc_path" RUSTDOC="$rustdoc_path" rustup run "$toolchain" cargo test --locked --manifest-path "$manifest"
RUSTC="$rustc_path" RUSTDOC="$rustdoc_path" rustup run "$toolchain" cargo clippy --locked --manifest-path "$manifest" --all-targets -- -D warnings
RUSTC="$rustc_path" RUSTDOC="$rustdoc_path" rustup run "$toolchain" cargo clippy --locked --manifest-path "$manifest" --release --target wasm32-wasip2 -- -D warnings

bash scripts/build-pumpkin.sh
printf 'pumpkin checks: ok\n'
