#!/bin/sh
# Builds and tests Odyn on Linux, in Docker, and checks that the Windows code compiles.
# The repository is mounted read-only and copied, so the container never writes into it.
set -eu

repo=$(cd "$(dirname "$0")/.." && pwd)
image=odyn-cross-check

docker build -t "$image" --build-arg "BUN_VERSION=$(bun --version)" \
  -f "$repo/scripts/cross-check.Dockerfile" "$repo/scripts"

# The volumes keep the downloads and the build between runs.
docker run --rm \
  -v "$repo:/src:ro" \
  -v odyn-cross-cargo:/usr/local/cargo/registry \
  -v odyn-cross-target:/work/target \
  -v odyn-cross-modules:/work/node_modules \
  "$image" sh -eu -c '
    tar -C /src -c --exclude=./target --exclude=./node_modules --exclude=./build \
      --exclude=./.svelte-kit --exclude=./.git --exclude=./docs \
      --exclude=./src-tauri/Cargo.lock \
      --exclude=./crates/odyn-speech/tests/fixtures . | tar -C /work -x
    bun install --frozen-lockfile
    bun run check
    bun run test
    bun run build
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo build -p odyn --locked
    # The C++ speech library is not built for Windows here. An empty one stands in,
    # which is enough to check the Rust code: clippy links nothing.
    mkdir -p /tmp/no-speech/lib && echo "{}" > /tmp/no-speech/lib/transcribe-link.json
    TRANSCRIBE_DIR=/tmp/no-speech cargo clippy --workspace --all-targets --locked \
      --target x86_64-pc-windows-msvc -- -D warnings
  '
echo "Linux build and tests passed. The Windows code compiles."
