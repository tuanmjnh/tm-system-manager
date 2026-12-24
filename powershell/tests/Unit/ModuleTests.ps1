# TM-WinCare - Unit Tests for Functional Modules
# Adheres to Section 15 of TM-WinCare-Architecture-v1.2.md

$testRoot = $PSScriptRoot
$srcRoot = Join-Path $testRoot "../../src"

Write-Host "=========================================================" -ForegroundColor Cyan
Write-Host "           TM-WINCARE - MODULES TEST SUITE              " -ForegroundColor White
Write-Host "=========================================================" -ForegroundColor Cyan

. (Join-Path $srcRoot "Core/Bootstrap.ps1")
. (Join-Path $srcRoot "Modules/Licensing/LicenseModel.ps1")
. (Join-Path $srcRoot "Modules/Dashboard/Dashboard.ps1")
. (Join-Path $srcRoot "Modules/PostInstall/PostInstall.ps1")
. (Join-Path $srcRoot "Modules/Optimization/Optimization.ps1")
. (Join-Path $srcRoot "Modules/Maintenance/Maintenance.ps1")
. (Join-Path $srcRoot "Modules/WindowsUpdate/WindowsUpdate.ps1")
. (Join-Path $srcRoot "Modules/Repair/Repair.ps1")
. (Join-Path $srcRoot "Modules/Network/Network.ps1")
. (Join-Path $srcRoot "Modules/Printer/Printer.ps1")
. (Join-Path $srcRoot "Modules/Cleanup/WindowsCleanup.ps1")
. (Join-Path $srcRoot "Modules/Cleanup/AiDevCleanup.ps1")
. (Join-Path $srcRoot "Modules/Privacy/Privacy.ps1")
. (Join-Path $srcRoot "Modules/Accounts/Accounts.ps1")
. (Join-Path $srcRoot "Modules/QuickCommands/QuickCommands.ps1")
. (Join-Path $srcRoot "Modules/BackupRestore/BackupRestore.ps1")

$passed = 0
$failed = 0

function Assert-ModuleTest {
    param (
        [string]$Name,
        [scriptblock]$TestBlock
    )
    try {
        $result = & $TestBlock
        if ($result) {
            Write-Host " [PASS] $Name" -ForegroundColor Green
            $script:passed++
        } else {
            Write-Host " [FAIL] $Name (Condition returned false)" -ForegroundColor Red
            $script:failed++
        }
    } catch {
        Write-Host " [FAIL] $Name (Exception: $($_.Exception.Message))" -ForegroundColor Red
        $script:failed++
    }
}

# 1. Test System Cleanup Catalog
Assert-ModuleTest -Name "Verify System Cleanup Catalog JSON" -TestBlock {
    $catalogPath = Join-Path $testRoot "../../data/cleanup-catalog/system-cleanup.json"
    $items = Get-Content -Path $catalogPath -Raw -Encoding UTF8 | ConvertFrom-Json
    return ($items.Count -ge 5)
}

# 2. Test AI & Developer Cleanup Catalog
Assert-ModuleTest -Name "Verify AI & Dev Cleanup Catalog JSON" -TestBlock {
    $catalogPath = Join-Path $testRoot "../../data/cleanup-catalog/aidev-cleanup.json"
    $items = Get-Content -Path $catalogPath -Raw -Encoding UTF8 | ConvertFrom-Json
    # Verify Ollama has safety preservation
    $ollama = $items | Where-Object { $_.id -eq "AIDEV_OLLAMA" }
    return ($items.Count -ge 5 -and $ollama.safeToDelete -eq $false)
}

# 3. Test Network Overview logic
Assert-ModuleTest -Name "Query Active Network Adapters" -TestBlock {
    $adapters = Get-NetAdapter -ErrorAction SilentlyContinue
    return ($null -ne $adapters)
}

# 4. Test Volume query logic
Assert-ModuleTest -Name "Query Storage Volumes & Health" -TestBlock {
    $vols = Get-Volume -ErrorAction SilentlyContinue | Where-Object { $null -ne $_.DriveLetter }
    return ($vols.Count -ge 1)
}

# 5. Test Spooler Health function
Assert-ModuleTest -Name "Inspect Print Spooler Service Status" -TestBlock {
    $spooler = Get-Service -Name Spooler -ErrorAction SilentlyContinue
    return ($null -ne $spooler)
}

# 6. Test Product Key Normalization & Formatting
Assert-ModuleTest -Name "Validate Product Key Formatting Logic" -TestBlock {
    $raw1 = "w269n-wfg6x-yvc9b-4j6c9-t83gx"
    $raw2 = "w269nwfg6xyvc9b4j6c9t83gx"
    $f1 = Format-ProductKey -RawKey $raw1
    $f2 = Format-ProductKey -RawKey $raw2
    $fBad = Format-ProductKey -RawKey "INVALID-KEY-123"
    return ($f1 -eq "W269N-WFG6X-YVC9B-4J6C9-T83GX" -and $f2 -eq "W269N-WFG6X-YVC9B-4J6C9-T83GX" -and $null -eq $fBad)
}

# 7. Test Activation Functions Availability
Assert-ModuleTest -Name "Verify Windows & Office Activation Handlers" -TestBlock {
    $hasWinAct = [bool](Get-Command "Invoke-WindowsKeyActivation" -ErrorAction SilentlyContinue)
    $hasOffAct = [bool](Get-Command "Invoke-OfficeKeyActivation" -ErrorAction SilentlyContinue)
    $hasOsppFinder = [bool](Get-Command "Find-OfficeOsppPath" -ErrorAction SilentlyContinue)
    return ($hasWinAct -and $hasOffAct -and $hasOsppFinder)
}

Assert-ModuleTest -Name "Office removal refuses ambiguous suffix" -TestBlock {
    $m = Resolve-OfficeKeyMatch -PartialKey "ABCDE" -Candidates @("BBBBB-CCCCC-DDDDD-FFFFF-ABCDE","GGGGG-HHHHH-JJJJJ-KKKKK-ABCDE")
    $body = Get-Content (Join-Path $srcRoot "Modules/PostInstall/Activation.ps1") -Raw
    $guardIndex = $body.IndexOf('$suffixCounts[$suffix] -gt 1')
    $unpkeyIndex = $body.IndexOf('"/unpkey:$suffix"')
    return ($m.Status -eq "Ambiguous" -and $guardIndex -ge 0 -and $unpkeyIndex -ge 0 -and $guardIndex -lt $unpkeyIndex -and (Get-Command "Invoke-UninstallOfficeKey" -ErrorAction SilentlyContinue))
}

Assert-ModuleTest -Name "Windows removal performs post-command verification" -TestBlock {
    $body = Get-Content (Join-Path $srcRoot "Modules/PostInstall/Activation.ps1") -Raw
    return ($body -match 'if\s*\(\s*-not\s*\(Verify-WindowsUninstall\)\s*\)' -and (Get-Command "Verify-WindowsUninstall" -ErrorAction SilentlyContinue))
}

# 8. Test Full System Auto Optimize Function Availability
Assert-ModuleTest -Name "Verify Full System Auto Optimize Handler" -TestBlock {
    return [bool](Get-Command "Invoke-FullSystemAutoOptimize" -ErrorAction SilentlyContinue)
}

# 9. Test Full Sequential Repair Pipeline Handler
Assert-ModuleTest -Name "Verify Full Sequential Repair Pipeline Handler" -TestBlock {
    return [bool](Get-Command "Invoke-FullSequentialRepair" -ErrorAction SilentlyContinue)
}

Assert-ModuleTest -Name "Verify Windows Update Manager menu handler" -TestBlock {
    return [bool](Get-Command "Show-TMWindowsUpdateMenu" -ErrorAction SilentlyContinue)
}
Assert-ModuleTest -Name "Verify LicenseModel handlers are loaded" -TestBlock {
    return [bool](Get-Command "Get-TMInventorySnapshot" -ErrorAction SilentlyContinue)
}

Write-Host "---------------------------------------------------------" -ForegroundColor DarkGray
Write-Host " Results: $passed passed, $failed failed." -ForegroundColor $(if ($failed -eq 0) { "Green" } else { "Red" })
Write-Host "=========================================================" -ForegroundColor Cyan

if ($failed -gt 0) { exit 1 } else { exit 0 }
