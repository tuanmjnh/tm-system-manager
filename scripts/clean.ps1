$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$TargetDir = Join-Path $ProjectRoot "target"
if (-not (Test-Path -LiteralPath $TargetDir)) {
    Write-Host "Nothing to clean: '$TargetDir' does not exist."
    exit 0
}

$ResolvedTarget = (Resolve-Path -LiteralPath $TargetDir).Path
$Expected = [System.IO.Path]::GetFullPath($TargetDir)
if ($ResolvedTarget -ne $Expected -or (Split-Path -Leaf $ResolvedTarget) -ne "target") {
    throw "Cleanup refused: '$ResolvedTarget' is not the project target directory."
}

Remove-Item -LiteralPath $ResolvedTarget -Recurse -Force
Write-Host "Removed project build directory: $ResolvedTarget"
