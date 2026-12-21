#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$ROOT"
cargo fmt --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
