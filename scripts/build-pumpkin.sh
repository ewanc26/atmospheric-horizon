#!/usr/bin/env bash
# Build the Pumpkin plugin component (crates/atmospheric-pumpkin) for
# wasm32-wasip2 and print the path of the .wasm file to install.
#
# The crate is an rlib so it builds and tests on the host; the component is
# the same crate linked as a cdylib for the WASI target.
set -euo pipefail

repo_root="$(git rev-parse --show-toplevel)"
cd "$repo_root/crates/atmospheric-pumpkin"

profile="release"
if [[ "${1:-}" == "--debug" ]]; then
  profile="dev"
fi

# Homebrew's cargo/rustc can shadow the rustup shims. Use the toolchain
# selected by rust-toolchain.toml explicitly, so the pinned 1.95 WASI std is
# the one that links the component.
toolchain="$(rustup show active-toolchain | awk '{print $1}')"
rustc_path="$(rustup which rustc)"
rustup target add --toolchain "$toolchain" wasm32-wasip2 >/dev/null

# Cargo resolves `rustc` from PATH even under `rustup run`; an earlier
# Homebrew rustc would then look in its own WASI sysroot and fail.
RUSTC="$rustc_path" rustup run "$toolchain" cargo rustc -p atmospheric-pumpkin --locked \
  --profile "$profile" --target wasm32-wasip2 --crate-type cdylib

out_dir="release"
if [[ "$profile" == "dev" ]]; then
  out_dir="debug"
fi
artifact="$PWD/target/wasm32-wasip2/$out_dir/atmospheric_pumpkin.wasm"
if [[ ! -f "$artifact" ]]; then
  printf 'build-pumpkin: expected %s was not produced\n' "$artifact" >&2
  exit 1
fi
printf '%s\n' "$artifact"
