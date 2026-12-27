param(
    [Parameter(Position = 0)]
    [ValidateSet("patch", "minor", "major")]
    [string]$Part = "patch",

    [string]$Set = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$CargoToml = Join-Path $RepoRoot "Cargo.toml"

if (-not (Test-Path $CargoToml)) {
    throw "Cargo.toml not found at $CargoToml"
}

$content = Get-Content -Path $CargoToml -Raw
$match = [regex]::Match($content, '(?ms)(\[workspace\.package\].*?^version\s*=\s*")(\d+)\.(\d+)\.(\d+)(")')
if (-not $match.Success) {
    throw "Could not find [workspace.package] version = `"x.y.z`" in $CargoToml"
}

$major = [int]$match.Groups[2].Value
$minor = [int]$match.Groups[3].Value
$patch = [int]$match.Groups[4].Value
$current = "$major.$minor.$patch"

if ($Set -ne "") {
    if ($Set -notmatch '^\d+\.\d+\.\d+$') {
        throw "Invalid version '$Set'. Expected semver format x.y.z (e.g. 0.2.0)."
    }
    $next = $Set
} else {
    switch ($Part) {
        "patch" { $patch += 1 }
        "minor" { $minor += 1; $patch = 0 }
        "major" { $major += 1; $minor = 0; $patch = 0 }
    }
    $next = "$major.$minor.$patch"
}

Write-Host "Bumping workspace version: $current -> $next" -ForegroundColor Cyan

$hasSetVersion = $false
try {
    & cargo set-version --version *> $null
    if ($LASTEXITCODE -eq 0) { $hasSetVersion = $true }
} catch {
    $hasSetVersion = $false
}

Push-Location $RepoRoot
try {
    if ($hasSetVersion) {
        if ($Set -ne "") {
            & cargo set-version --workspace $Set
        } else {
            & cargo set-version --workspace --bump $Part
        }
        if ($LASTEXITCODE -ne 0) {
            throw "cargo set-version failed (exit code $LASTEXITCODE)."
        }
    } else {
        Write-Host "(cargo-edit not installed; updating [workspace.package] in Cargo.toml directly)" -ForegroundColor DarkGray
        $updated = [regex]::Replace(
            $content,
            '(?ms)(\[workspace\.package\].*?^version\s*=\s*")(\d+)\.(\d+)\.(\d+)(")',
            { param($m) $m.Groups[1].Value + $next + $m.Groups[5].Value },
            1
        )
        [System.IO.File]::WriteAllText($CargoToml, $updated, (New-Object System.Text.UTF8Encoding($false)))
    }
    Write-Host "Updated! Run 'cargo build --release' to compile v$next." -ForegroundColor Green
} finally {
    Pop-Location
}
