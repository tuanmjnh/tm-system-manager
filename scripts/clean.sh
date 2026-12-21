#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
TARGET_DIR="$ROOT/target"
if [[ ! -e "$TARGET_DIR" ]]; then
  echo "Nothing to clean: '$TARGET_DIR' does not exist."
  exit 0
fi
RESOLVED="$(cd "$TARGET_DIR" && pwd -P)"
if [[ "$RESOLVED" != "$TARGET_DIR" || "$(basename "$RESOLVED")" != "target" ]]; then
  echo "Cleanup refused: '$RESOLVED' is not the project target directory." >&2
  exit 1
fi
rm -rf -- "$RESOLVED"
echo "Removed project build directory: $RESOLVED"
