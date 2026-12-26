param(
    [string]$Message = "update",
    [switch]$SkipTest
)

$ErrorActionPreference = "Stop"
$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$configPath = Join-Path $scriptDir "deploy.local.json"

if (-not (Test-Path $configPath)) {
    Write-Error "Missing $configPath. Copy deploy.local.json.example to deploy.local.json and set deploymentId."
}

$cfg = Get-Content $configPath -Raw | ConvertFrom-Json
$deploymentId = [string]$cfg.deploymentId
if ([string]::IsNullOrWhiteSpace($deploymentId) -or $deploymentId -eq "<YOUR_DEPLOYMENT_ID>") {
    Write-Error "Please set a valid deploymentId in $configPath."
}

Push-Location $scriptDir
try {
    if (-not $SkipTest) {
        Write-Host "[1/3] Running selftest.js..." -ForegroundColor Cyan
        node (Join-Path $scriptDir "selftest.js")
        if ($LASTEXITCODE -ne 0) {
            throw "selftest.js failed (exit code $LASTEXITCODE)."
        }
    }

    Write-Host "[2/3] Pushing code with clasp..." -ForegroundColor Cyan
    clasp push --force
    if ($LASTEXITCODE -ne 0) {
        throw "clasp push failed (exit code $LASTEXITCODE)."
    }

    Write-Host "[3/3] Updating deployment $deploymentId..." -ForegroundColor Cyan
    clasp deploy -i $deploymentId -d $Message
    if ($LASTEXITCODE -ne 0) {
        throw "clasp deploy failed (exit code $LASTEXITCODE)."
    }

    Write-Host "Done! Deployment updated without changing the /exec URL." -ForegroundColor Green
} finally {
    Pop-Location
}
