$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
Push-Location $ProjectRoot
try {
    cargo fmt --check
    cargo check --all-targets
    cargo clippy --all-targets -- -D warnings
} finally { Pop-Location }
