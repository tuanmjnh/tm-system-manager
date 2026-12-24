# TM-WinCare - Unit Tests for Windows Update Manager
# Adheres to Section 15 of TM-WinCare-Architecture-v1.2.md

$testRoot = $PSScriptRoot
$srcRoot = Join-Path $testRoot "../../src"

Write-Host "=========================================================" -ForegroundColor Cyan
Write-Host "            TM-WINCARE - UPDATE TEST SUITE              " -ForegroundColor White
Write-Host "=========================================================" -ForegroundColor Cyan

$passed = 0
$failed = 0

function Assert-Test {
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

. (Join-Path $srcRoot "Modules/WindowsUpdate/WindowsUpdate.ps1")

Assert-Test -Name "Recommended mode preserves automatic security updates" -TestBlock {
    $p = Get-TMWindowsUpdatePlan -Mode Recommended
    $au = $p.Registry | Where-Object Name -eq "AUOptions"
    $no = $p.Registry | Where-Object Name -eq "NoAutoUpdate"
    return ($au.Value -eq 4 -and $no.Value -eq 0 -and $p.Services.Count -eq 0 -and $p.Tasks.Count -eq 0)
}

Assert-Test -Name "Disable automatic mode is policy-only" -TestBlock {
    $p = Get-TMWindowsUpdatePlan -Mode DisableAutomatic
    return (($p.Registry | Where-Object Name -eq "NoAutoUpdate").Value -eq 1 -and
            ($p.Registry | Where-Object Name -eq "AUOptions").Value -eq 1 -and
            $p.Services.Count -eq 0)
}

Assert-Test -Name "Advanced mode disables only the three update services and named tasks" -TestBlock {
    $p = Get-TMWindowsUpdatePlan -Mode Advanced
    $names = ($p.Services | ForEach-Object Name | Sort-Object) -join ","
    $allDisabled = ($p.Services | Where-Object { $_.StartMode -ne "Disabled" }).Count -eq 0
    $expectedTasks = @(
        "\Microsoft\Windows\WindowsUpdate\Scheduled Start",
        "\Microsoft\Windows\UpdateOrchestrator\Schedule Scan",
        "\Microsoft\Windows\UpdateOrchestrator\Schedule Scan Static Task",
        "\Microsoft\Windows\UpdateOrchestrator\USO_UxBroker"
    )
    $taskIds = ($p.Tasks | ForEach-Object { "$($_.Path)$($_.Name)" } | Sort-Object) -join ","
    $expectedIds = ($expectedTasks | Sort-Object) -join ","
    return ($names -eq "BITS,UsoSvc,wuauserv" -and $allDisabled -and $p.Registry.Count -eq 0 -and
            $p.Tasks.Count -eq 4 -and $taskIds -eq $expectedIds)
}

Assert-Test -Name "Domain, WSUS, MDM and foreign policy are centrally managed" -TestBlock {
    $cases = @(
        @{ PartOfDomain = $true; WsusServer = ""; MdmManaged = $false; PoliciesPresent = @() },
        @{ PartOfDomain = $false; WsusServer = "http://wsus"; MdmManaged = $false; PoliciesPresent = @() },
        @{ PartOfDomain = $false; WsusServer = ""; MdmManaged = $true; PoliciesPresent = @() },
        @{ PartOfDomain = $false; WsusServer = ""; MdmManaged = $false; PoliciesPresent = @("NoAutoUpdate") }
    )
    foreach ($c in $cases) {
        if (-not (Test-TMWindowsUpdateCentrallyManaged -State ([pscustomobject]$c)).Managed) { return $false }
    }
    $clean = Test-TMWindowsUpdateCentrallyManaged -State ([pscustomobject]@{ PartOfDomain = $false; WsusServer = ""; MdmManaged = $false; PoliciesPresent = @() })
    return ($clean.Managed -eq $false)
}

Assert-Test -Name "Policy-only state without a TM-WinCare snapshot is refused" -TestBlock {
    $state = [pscustomobject]@{
        PartOfDomain = $false
        WsusServer = ""
        MdmManaged = $false
        AUOptions = 3
        NoAutoUpdate = 0
        PoliciesPresent = @('AUOptions', 'NoAutoUpdate')
    }
    $r = Test-TMWindowsUpdateCentrallyManaged -State $state
    return ($r.Managed -eq $true -and $r.SelfManaged -eq $false -and $r.Reason -match 'not set by TM-WinCare')
}

Assert-Test -Name "Policies that match the TM-WinCare snapshot are not centrally managed" -TestBlock {
    $state = [pscustomobject]@{
        PartOfDomain = $false
        WsusServer = ""
        MdmManaged = $false
        AUOptions = 4
        NoAutoUpdate = 0
        PoliciesPresent = @("AUOptions", "NoAutoUpdate")
        OwnedPolicies = @{ AUOptions = 4; NoAutoUpdate = 0 }
    }
    $r = Test-TMWindowsUpdateCentrallyManaged -State $state
    return ($r.Managed -eq $false -and $r.SelfManaged -eq $true -and $r.OwnedReason -match "\[7\]")
}

Assert-Test -Name "A policy changed after the TM-WinCare snapshot blocks changes" -TestBlock {
    $state = [pscustomobject]@{
        PartOfDomain = $false
        WsusServer = ""
        MdmManaged = $false
        AUOptions = 2
        NoAutoUpdate = 0
        PoliciesPresent = @("AUOptions", "NoAutoUpdate")
        OwnedPolicies = @{ AUOptions = 4; NoAutoUpdate = 0 }
    }
    return (Test-TMWindowsUpdateCentrallyManaged -State $state).Managed
}

Assert-Test -Name "A foreign policy next to the TM-WinCare snapshot blocks changes" -TestBlock {
    $state = [pscustomobject]@{
        PartOfDomain = $false
        WsusServer = ""
        MdmManaged = $false
        AUOptions = 4
        NoAutoUpdate = 0
        PoliciesPresent = @("AUOptions", "NoAutoUpdate", "TargetGroup")
        OwnedPolicies = @{ AUOptions = 4; NoAutoUpdate = 0 }
    }
    return (Test-TMWindowsUpdateCentrallyManaged -State $state).Managed
}

Assert-Test -Name "Plan verification reports missing values" -TestBlock {
    $p = Get-TMWindowsUpdatePlan -Mode Recommended
    $state = [pscustomobject]@{ NoAutoUpdate = 0; AUOptions = 3; Services = @(); Tasks = @() }
    $r = Test-TMWindowsUpdatePlanApplied -Plan $p -State $state
    return ($r.Applied -eq $false -and $r.Mismatches -match "AUOptions")
}

Assert-Test -Name "Restore selects only TM-WinCare update snapshots" -TestBlock {
    $backups = @(
        [pscustomobject]@{ Id = "2026-01-01_000000"; TaskId = "AUTO_OPT_FULL" },
        [pscustomobject]@{ Id = "2026-01-02_000000"; TaskId = "WU_RECOMMENDED" },
        [pscustomobject]@{ Id = "2026-01-03_000000"; TaskId = "WU_DISABLE_ADVANCED" },
        [pscustomobject]@{ Id = "2026-01-04_000000"; TaskId = "AUTO_OPT_FULL" })
    $pick = Get-TMWindowsUpdateBackup -Backups $backups
    return ($pick.Id -eq "2026-01-03_000000")
}

Assert-Test -Name "Safe optimization profiles never disable updates" -TestBlock {
    $profiles = Get-Content (Join-Path $PSScriptRoot "../../data/optimization-profiles/profiles.json") -Raw | ConvertFrom-Json
    $bad = $profiles | Where-Object { ($_ | ConvertTo-Json -Depth 8) -match "NoAutoUpdate|wuauserv|Disable.*Update" }
    return ($null -eq $bad)
}

Assert-Test -Name "Applicable plan keeps only update entries the machine has" -TestBlock {
    $p = Get-TMWindowsUpdatePlan -Mode Advanced
    $state = [pscustomobject]@{
        Services = @(
            [pscustomobject]@{ Name = "wuauserv"; StartMode = "Manual"; Status = "Stopped" })
        Tasks = @(
            [pscustomobject]@{ Path = "\Microsoft\Windows\WindowsUpdate\"; Name = "Scheduled Start"; Enabled = $true },
            [pscustomobject]@{ Path = "\Microsoft\Windows\UpdateOrchestrator\"; Name = "Schedule Scan"; Enabled = $true })
    }
    $filtered = Select-TMWindowsUpdateApplicablePlan -Plan $p -State $state
    if ($filtered.Services.Count -ne 1 -or $filtered.Tasks.Count -ne 2) { return $false }
    $disabledState = [pscustomobject]@{
        Services = @(
            [pscustomobject]@{ Name = "wuauserv"; StartMode = "Disabled"; Status = "Stopped" })
        Tasks = @(
            [pscustomobject]@{ Path = "\Microsoft\Windows\WindowsUpdate\"; Name = "Scheduled Start"; Enabled = $false },
            [pscustomobject]@{ Path = "\Microsoft\Windows\UpdateOrchestrator\"; Name = "Schedule Scan"; Enabled = $false })
    }
    return (Test-TMWindowsUpdatePlanApplied -Plan $filtered -State $disabledState).Applied
}

Assert-Test -Name "Restore verification compares the manifest with observed state" -TestBlock {
    $manifest = [pscustomobject]@{
        registry = @([pscustomobject]@{ path = "x"; name = "AUOptions"; existed = $true; oldValue = 2 })
        services = @()
        tasks = @()
    }
    $badState = [pscustomobject]@{ NoAutoUpdate = 0; AUOptions = 4; Services = @(); Tasks = @() }
    $bad = Test-TMWindowsUpdateRestoreApplied -Manifest $manifest -State $badState
    if ($bad.Applied -ne $false -or $bad.Mismatches -notmatch "AUOptions") { return $false }
    $goodState = [pscustomobject]@{ NoAutoUpdate = 0; AUOptions = 2; Services = @(); Tasks = @() }
    $good = Test-TMWindowsUpdateRestoreApplied -Manifest $manifest -State $goodState
    return ($good.Applied -eq $true)
}

Write-Host "---------------------------------------------------------" -ForegroundColor DarkGray
Write-Host " Results: $passed passed, $failed failed." -ForegroundColor $(if ($failed -eq 0) { "Green" } else { "Red" })
Write-Host "=========================================================" -ForegroundColor Cyan
if ($failed -gt 0) { exit 1 }
