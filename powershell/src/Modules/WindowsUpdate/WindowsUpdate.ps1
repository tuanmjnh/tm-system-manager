# TM-WinCare - Windows Update Manager
# Read-only state inspection, central-management detection, policy plans and the
# audited apply/verify/restore flows. Plans only disable services/tasks or write
# policy values; they never delete files.

# TM-WinCare keeps a snapshot of the policy values it wrote, outside the policy
# paths. A policy value that still matches this snapshot is ours, not an
# administrator's, so a second run of the same mode is not refused as managed.
$script:TMWindowsUpdateMarkerPath = "HKLM:\SOFTWARE\TM-WinCare\WindowsUpdate"

function Get-TMWindowsUpdateOwnedPolicies {
    $owned = @{}
    try {
        if (-not (Test-Path $script:TMWindowsUpdateMarkerPath)) { return $owned }
        $props = Get-ItemProperty -Path $script:TMWindowsUpdateMarkerPath -ErrorAction Stop
        foreach ($name in @("AUOptions", "NoAutoUpdate")) {
            if ($null -ne $props.$name) { $owned[$name] = [int]$props.$name }
        }
    } catch {}
    return $owned
}

function Save-TMWindowsUpdateOwnedPolicies {
    param (
        [object[]]$Registry,
        [string]$TaskId
    )
    if (-not $Registry -or @($Registry).Count -eq 0) { return $true }
    try {
        if (-not (Test-Path -LiteralPath $script:TMWindowsUpdateMarkerPath)) {
            New-Item -Path $script:TMWindowsUpdateMarkerPath -Force | Out-Null
        }
        foreach ($entry in @($Registry)) {
            Set-ItemProperty -Path $script:TMWindowsUpdateMarkerPath -Name $entry.Name -Value ([int]$entry.Value) -Type DWord -ErrorAction Stop
        }
        Set-ItemProperty -Path $script:TMWindowsUpdateMarkerPath -Name "TaskId" -Value "$TaskId" -ErrorAction Stop
        Set-ItemProperty -Path $script:TMWindowsUpdateMarkerPath -Name "AppliedAt" -Value (Get-Date).ToString("o") -ErrorAction Stop
        return $true
    } catch {
        return $false
    }
}

function Clear-TMWindowsUpdateOwnedPolicies {
    try {
        if (Test-Path $script:TMWindowsUpdateMarkerPath) {
            Remove-Item -Path $script:TMWindowsUpdateMarkerPath -Recurse -Force -ErrorAction Stop
        }
    } catch {}
}

function Test-TMWindowsUpdatePolicyOwned {
    param (
        [object]$State,
        [string]$Name
    )
    if (-not $State.PSObject.Properties["OwnedPolicies"]) { return $false }
    $owned = $State.OwnedPolicies
    if (-not ($owned -is [System.Collections.IDictionary]) -or -not $owned.Contains($Name)) { return $false }
    $current = switch ($Name) {
        "AUOptions" { $State.AUOptions }
        "NoAutoUpdate" { $State.NoAutoUpdate }
        default { return $false }
    }
    return ($null -ne $current -and [int]$current -eq [int]$owned[$Name])
}

function Get-TMWindowsUpdateState {
    $state = [PSCustomObject]@{
        Edition = ""
        Build = 0
        PartOfDomain = $false
        WsusServer = ""
        MdmManaged = $false
        NoAutoUpdate = 0
        AUOptions = 0
        PauseStartTime = ""
        PauseExpiryTime = ""
        PoliciesPresent = @()
        OwnedPolicies = @{}
        Services = @()
        Tasks = @()
    }

    $wuPath = "HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate"
    $auPath = "$wuPath\AU"

    try {
        $cv = Get-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion" -ErrorAction SilentlyContinue
        if ($cv) {
            $state.Edition = "$($cv.EditionID)"
            if ($cv.CurrentBuild) { $state.Build = [int]$cv.CurrentBuild }
        }
    } catch {}

    try {
        $cs = Get-CimInstance -ClassName Win32_ComputerSystem -ErrorAction SilentlyContinue
        if ($cs) { $state.PartOfDomain = [bool]$cs.PartOfDomain }
    } catch {}

    try {
        $wu = Get-ItemProperty -Path $wuPath -ErrorAction SilentlyContinue
        if ($wu -and $wu.WUServer) { $state.WsusServer = "$($wu.WUServer)" }
    } catch {}

    try {
        if (Test-Path "HKLM:\SOFTWARE\Microsoft\Enrollments") {
            $enrollments = Get-ChildItem -Path "HKLM:\SOFTWARE\Microsoft\Enrollments" -ErrorAction SilentlyContinue
            foreach ($e in $enrollments) {
                $props = Get-ItemProperty -Path $e.PSPath -ErrorAction SilentlyContinue
                # ProviderID/UPN separates real MDM enrolment from stale provisioning keys.
                if ($props -and $props.EnrollmentState -eq 1 -and ($props.ProviderID -or $props.UPN)) {
                    $state.MdmManaged = $true
                    break
                }
            }
        }
    } catch {}

    try {
        $au = Get-ItemProperty -Path $auPath -ErrorAction SilentlyContinue
        if ($au) {
            if ($null -ne $au.NoAutoUpdate) { $state.NoAutoUpdate = [int]$au.NoAutoUpdate }
            if ($null -ne $au.AUOptions) { $state.AUOptions = [int]$au.AUOptions }
        }
    } catch {}

    try {
        $ux = Get-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings" -ErrorAction SilentlyContinue
        if ($ux) {
            if ($ux.PauseUpdatesStartTime) { $state.PauseStartTime = "$($ux.PauseUpdatesStartTime)" }
            if ($ux.PauseUpdatesExpiryTime) { $state.PauseExpiryTime = "$($ux.PauseUpdatesExpiryTime)" }
        }
    } catch {}

    $policies = @()
    foreach ($path in @($wuPath, $auPath)) {
        try {
            $props = Get-ItemProperty -Path $path -ErrorAction SilentlyContinue
            if ($props) {
                $policies += @($props.PSObject.Properties | Where-Object { $_.Name -notlike "PS*" } | ForEach-Object { $_.Name })
            }
        } catch {}
    }
    $state.PoliciesPresent = @($policies | Select-Object -Unique)
    $state.OwnedPolicies = Get-TMWindowsUpdateOwnedPolicies

    $services = @()
    foreach ($name in @("wuauserv", "BITS", "UsoSvc")) {
        try {
            $svc = Get-Service -Name $name -ErrorAction Stop
            $startMode = ""
            try {
                $cim = Get-CimInstance -ClassName Win32_Service -Filter "Name='$name'" -ErrorAction SilentlyContinue
                if ($cim) { $startMode = "$($cim.StartMode)" }
            } catch {}
            $services += [PSCustomObject]@{
                Name = $svc.Name
                StartMode = $startMode
                Status = "$($svc.Status)"
            }
        } catch {}
    }
    $state.Services = @($services)

    $tasks = @()
    $taskPaths = @(
        "\Microsoft\Windows\WindowsUpdate\Scheduled Start",
        "\Microsoft\Windows\UpdateOrchestrator\Schedule Scan",
        "\Microsoft\Windows\UpdateOrchestrator\Schedule Scan Static Task",
        "\Microsoft\Windows\UpdateOrchestrator\USO_UxBroker"
    )
    foreach ($fullPath in $taskPaths) {
        $taskName = Split-Path -Path $fullPath -Leaf
        $taskFolder = Split-Path -Path $fullPath -Parent
        if (-not $taskFolder.EndsWith("\")) { $taskFolder = "$taskFolder\" }
        try {
            $task = Get-ScheduledTask -TaskPath $taskFolder -TaskName $taskName -ErrorAction Stop
            $tasks += [PSCustomObject]@{
                Path = $taskFolder
                Name = $taskName
                Enabled = [bool]$task.Settings.Enabled
            }
        } catch {}
    }
    $state.Tasks = @($tasks)

    return $state
}

function Test-TMWindowsUpdateCentrallyManaged {
    param (
        [object]$State
    )
    $reason = ""
    $selfManaged = $false
    $ownedReason = ""
    if ($State.PartOfDomain) {
        $reason = "Computer is domain-joined"
    } elseif ($State.WsusServer) {
        $reason = "WSUS server configured: $($State.WsusServer)"
    } elseif ($State.MdmManaged) {
        $reason = "Device is MDM managed"
    } elseif ($State.PoliciesPresent -and @($State.PoliciesPresent).Count -gt 0) {
        $parts = @()
        $ownedNames = @()
        foreach ($name in @($State.PoliciesPresent)) {
            if (Test-TMWindowsUpdatePolicyOwned -State $State -Name $name) {
                $ownedNames += $name
            } elseif ($name -eq "AUOptions") {
                $parts += "AUOptions=$($State.AUOptions)"
            } elseif ($name -eq "NoAutoUpdate") {
                $parts += "NoAutoUpdate=$($State.NoAutoUpdate)"
            } else {
                $parts += $name
            }
        }
        if ($parts.Count -gt 0) {
            $reason = "Windows Update policies present: $($parts -join ', ') (not set by TM-WinCare; Group Policy, WSUS or MDM owns them)"
        } elseif ($ownedNames.Count -gt 0) {
            $selfManaged = $true
            $ownedReason = "Windows Update policies match the TM-WinCare snapshot ($($ownedNames -join ', ')); run [7] to restore the previous values"
        }
    }

    return [PSCustomObject]@{
        Managed = [bool]($reason -ne "")
        Reason = $reason
        SelfManaged = [bool]$selfManaged
        OwnedReason = $ownedReason
    }
}

function Get-TMWindowsUpdatePlan {
    param (
        [ValidateSet("Recommended", "DisableAutomatic", "Advanced")]
        [string]$Mode = "Recommended"
    )

    $wuPath = "HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate"
    $auPath = "$wuPath\AU"

    $registry = @()
    $services = @()
    $tasks = @()

    switch ($Mode) {
        "Recommended" {
            # Keep automatic security updates ON: auto-download and scheduled install.
            $registry = @(
                [PSCustomObject]@{ Path = $auPath; Name = "AUOptions"; Value = 4 },
                [PSCustomObject]@{ Path = $auPath; Name = "NoAutoUpdate"; Value = 0 }
            )
        }
        "DisableAutomatic" {
            $registry = @(
                [PSCustomObject]@{ Path = $auPath; Name = "NoAutoUpdate"; Value = 1 },
                [PSCustomObject]@{ Path = $auPath; Name = "AUOptions"; Value = 1 }
            )
        }
        "Advanced" {
            $services = @(
                [PSCustomObject]@{ Name = "wuauserv"; StartMode = "Disabled" },
                [PSCustomObject]@{ Name = "BITS"; StartMode = "Disabled" },
                [PSCustomObject]@{ Name = "UsoSvc"; StartMode = "Disabled" }
            )
            $tasks = @(
                [PSCustomObject]@{ Path = "\Microsoft\Windows\WindowsUpdate\"; Name = "Scheduled Start"; Enabled = $false },
                [PSCustomObject]@{ Path = "\Microsoft\Windows\UpdateOrchestrator\"; Name = "Schedule Scan"; Enabled = $false },
                [PSCustomObject]@{ Path = "\Microsoft\Windows\UpdateOrchestrator\"; Name = "Schedule Scan Static Task"; Enabled = $false },
                [PSCustomObject]@{ Path = "\Microsoft\Windows\UpdateOrchestrator\"; Name = "USO_UxBroker"; Enabled = $false }
            )
        }
    }

    return [PSCustomObject]@{
        Mode = $Mode
        Registry = @($registry)
        Services = @($services)
        Tasks = @($tasks)
    }
}

function Test-TMWindowsUpdatePlanApplied {
    param (
        [object]$Plan,
        [object]$State
    )

    $mismatches = @()

    foreach ($item in @($Plan.Registry)) {
        $current = $null
        if ($State.PSObject.Properties[$item.Name]) { $current = $State.$($item.Name) }
        if ($null -eq $current -or "$current" -ne "$($item.Value)") {
            $mismatches += $item.Name
        }
    }

    foreach ($item in @($Plan.Services)) {
        $observed = @($State.Services | Where-Object { $_.Name -eq $item.Name })
        $svc = $observed | Select-Object -First 1
        if (-not $svc -or "$($svc.StartMode)" -ne "$($item.StartMode)") {
            $mismatches += $item.Name
        }
    }

    foreach ($item in @($Plan.Tasks)) {
        $observed = @($State.Tasks | Where-Object { $_.Path -eq $item.Path -and $_.Name -eq $item.Name })
        $task = $observed | Select-Object -First 1
        if (-not $task -or [bool]$task.Enabled -ne [bool]$item.Enabled) {
            $mismatches += $item.Name
        }
    }

    return [PSCustomObject]@{
        Applied = ($mismatches.Count -eq 0)
        Mismatches = ($mismatches -join ", ")
    }
}

function Get-TMWindowsUpdateBackupCandidates {
    param (
        [object[]]$Backups
    )
    if ($null -eq $Backups) { $Backups = @(Get-TMBackupList) }

    return @($Backups | Where-Object { $_.TaskId -like "WU_*" } |
        Where-Object { -not $_.Path -or -not (Test-Path (Join-Path $_.Path ".restored")) } |
        Sort-Object -Property Id -Descending)
}

function Get-TMWindowsUpdateBackup {
    param (
        [object[]]$Backups
    )
    $candidates = @(Get-TMWindowsUpdateBackupCandidates -Backups $Backups)
    if ($candidates.Count -eq 0) { return $null }
    return $candidates[0]
}

function Select-TMWindowsUpdateApplicablePlan {
    param (
        [object]$Plan,
        [object]$State
    )

    $services = @()
    foreach ($entry in @($Plan.Services)) {
        if (@($State.Services | Where-Object { $_.Name -eq $entry.Name }).Count -gt 0) { $services += $entry }
    }

    $tasks = @()
    foreach ($entry in @($Plan.Tasks)) {
        if (@($State.Tasks | Where-Object { $_.Path -eq $entry.Path -and $_.Name -eq $entry.Name }).Count -gt 0) { $tasks += $entry }
    }

    return [PSCustomObject]@{
        Mode = $Plan.Mode
        Registry = @($Plan.Registry)
        Services = @($services)
        Tasks = @($tasks)
    }
}

function Test-TMWindowsUpdateRestoreApplied {
    param (
        [object]$Manifest,
        [object]$State
    )

    $mismatches = @()

    foreach ($item in @($Manifest.registry)) {
        if (-not $item.name) { continue }
        if (-not $State.PSObject.Properties[$item.name]) { continue }
        $current = $State.$($item.name)
        if ([bool]$item.existed) {
            if ($item.name -eq "AUOptions" -or $item.name -eq "NoAutoUpdate") {
                if ($null -eq $current -or [int]$current -ne [int]$item.oldValue) { $mismatches += $item.name }
            } elseif ("$current" -ne "$($item.oldValue)") {
                $mismatches += $item.name
            }
        } elseif ($null -ne $current -and "$current" -ne "0") {
            $mismatches += $item.name
        }
    }

    foreach ($item in @($Manifest.services)) {
        $observed = @($State.Services | Where-Object { $_.Name -eq $item.name }) | Select-Object -First 1
        if (-not $observed -or "$($observed.StartMode)" -ne "$($item.startMode)") { $mismatches += $item.name }
    }

    foreach ($item in @($Manifest.tasks)) {
        $observed = @($State.Tasks | Where-Object { $_.Path -eq $item.path -and $_.Name -eq $item.name }) | Select-Object -First 1
        if (-not $observed -or [bool]$observed.Enabled -ne [bool]$item.enabled) { $mismatches += $item.name }
    }

    return [PSCustomObject]@{
        Applied = ($mismatches.Count -eq 0)
        Mismatches = ($mismatches -join ", ")
    }
}

function Show-TMWindowsUpdateStateSummary {
    param (
        [object]$State
    )

    $edition = if ($State.Edition) { $State.Edition } else { "unknown" }
    Write-Host ("  Edition / Build    : {0} (build {1})" -f $edition, $State.Build)
    Write-Host ("  Domain joined      : {0}" -f $State.PartOfDomain)
    Write-Host ("  WSUS server        : {0}" -f $(if ($State.WsusServer) { $State.WsusServer } else { "not configured" }))
    Write-Host ("  MDM managed        : {0}" -f $State.MdmManaged)

    $managed = Test-TMWindowsUpdateCentrallyManaged -State $State
    if ($managed.Managed) {
        Write-Host ("  Central management : {0}" -f $managed.Reason) -ForegroundColor Yellow
    } elseif ($managed.SelfManaged) {
        Write-Host ("  Central management : {0}" -f $managed.OwnedReason) -ForegroundColor Green
    } else {
        Write-Host "  Central management : not detected"
    }

    $policies = @($State.PoliciesPresent)
    Write-Host ("  Update policies    : {0}" -f $(if ($policies.Count -gt 0) { $policies -join ", " } else { "none" }))
    Write-Host ("  NoAutoUpdate / AUOptions : {0} / {1}" -f $State.NoAutoUpdate, $State.AUOptions)

    if ($State.PauseStartTime -or $State.PauseExpiryTime) {
        Write-Host ("  Pause start        : {0}" -f $(if ($State.PauseStartTime) { $State.PauseStartTime } else { "not set" }))
        Write-Host ("  Pause expiry       : {0}" -f $(if ($State.PauseExpiryTime) { $State.PauseExpiryTime } else { "not set" }))
    } else {
        Write-Host "  Pause              : not paused"
    }

    Write-Host "  Services:" -ForegroundColor Cyan
    if (@($State.Services).Count -eq 0) {
        Write-Host "    (none detected)"
    }
    foreach ($svc in @($State.Services)) {
        Write-Host ("    {0} - startup: {1}, status: {2}" -f $svc.Name, $svc.StartMode, $svc.Status)
    }

    Write-Host "  Scheduled tasks:" -ForegroundColor Cyan
    if (@($State.Tasks).Count -eq 0) {
        Write-Host "    (none detected)"
    }
    foreach ($task in @($State.Tasks)) {
        Write-Host ("    {0}{1} - enabled: {2}" -f $task.Path, $task.Name, $task.Enabled)
    }
}

function Show-TMWindowsUpdateAudit {
    Write-SubHeader "WINDOWS UPDATE - READ-ONLY AUDIT"
    Show-TMWindowsUpdateStateSummary -State (Get-TMWindowsUpdateState)
    Write-Host "No changes made." -ForegroundColor Green
}

function Invoke-TMWindowsUpdatePause {
    $state = Get-TMWindowsUpdateState
    if ($state.PauseStartTime -or $state.PauseExpiryTime) {
        Write-Host ("  Pause start  : {0}" -f $(if ($state.PauseStartTime) { $state.PauseStartTime } else { "not set" }))
        Write-Host ("  Pause expiry : {0}" -f $(if ($state.PauseExpiryTime) { $state.PauseExpiryTime } else { "not set" }))
    } else {
        Write-Host "  Updates are not currently paused."
    }
    Write-InfoMessage "Opening Windows Update settings. Pause updates from that page - TM-WinCare does not write pause values."
    Write-InfoMessage "No changes made by TM-WinCare."
    Start-Process "ms-settings:windowsupdate"
}

function Invoke-TMWindowsUpdatePlan {
    param (
        [string]$Mode,
        [string]$TaskId,
        [string]$TaskName,
        [string]$ImpactDescription,
        [string]$RiskLevel
    )

    if (-not (Assert-Admin $TaskName)) { return $false }

    $state = Get-TMWindowsUpdateState
    $managed = Test-TMWindowsUpdateCentrallyManaged -State $state
    if ($managed.Managed) {
        Write-ErrorMessage "Windows Update is centrally managed: $($managed.Reason). Nothing was changed."
        Write-InfoMessage "If these values were set by TM-WinCare, run [7] Restore Windows Update Defaults first; if they come from Group Policy, WSUS or MDM, this mode is unavailable on this machine."
        return $false
    }

    $plan = Get-TMWindowsUpdatePlan -Mode $Mode
    if (-not (Confirm-Action -TaskName $TaskName -ImpactDescription $ImpactDescription -RiskLevel $RiskLevel)) {
        Write-SkipMessage "$TaskName cancelled by user."
        return $false
    }

    $applicable = Select-TMWindowsUpdateApplicablePlan -Plan $plan -State $state
    foreach ($entry in @($plan.Services)) {
        if (@($applicable.Services | Where-Object { $_.Name -eq $entry.Name }).Count -eq 0) {
            Write-InfoMessage "Skipping service $($entry.Name): not present on this machine and therefore already not running."
        }
    }
    foreach ($entry in @($plan.Tasks)) {
        if (@($applicable.Tasks | Where-Object { $_.Path -eq $entry.Path -and $_.Name -eq $entry.Name }).Count -eq 0) {
            Write-InfoMessage "Skipping task $($entry.Path)$($entry.Name): not present on this machine and therefore already not running."
        }
    }
    $plan = $applicable

    $session = New-TMBackupSession -TaskId $TaskId -Description "Backup prior to $TaskName"
    $backupFailed = $false
    foreach ($entry in @($plan.Registry)) {
        if (-not (Backup-RegistryValue -Session $session -Path $entry.Path -Name $entry.Name)) { $backupFailed = $true }
    }
    foreach ($entry in @($plan.Services)) {
        if (-not (Backup-ServiceState -Session $session -ServiceName $entry.Name)) { $backupFailed = $true }
    }
    foreach ($entry in @($plan.Tasks)) {
        if (-not (Backup-ScheduledTaskState -Session $session -TaskPath $entry.Path -TaskName $entry.Name)) { $backupFailed = $true }
    }
    if ($backupFailed) {
        try { Remove-Item -Path $session.Directory -Recurse -Force } catch {}
        Write-ErrorMessage "Backup incomplete. Nothing was applied."
        return $false
    }

    $backupId = Save-TMBackupSession -Session $session
    if ($null -eq $backupId) {
        try { Remove-Item -Path $session.Directory -Recurse -Force } catch {}
        Write-ErrorMessage "Backup could not be saved. Nothing was applied."
        return $false
    }

    $appliedRegistry = @()
    foreach ($entry in @($plan.Registry)) {
        try {
            if (-not (Test-Path -LiteralPath $entry.Path)) {
                New-Item -Path $entry.Path -Force | Out-Null
            }
            Set-ItemProperty -Path $entry.Path -Name $entry.Name -Value $entry.Value -Type DWord -ErrorAction Stop
            Write-Success "Set $($entry.Name) = $($entry.Value)"
            $appliedRegistry += $entry
        } catch {
            Write-ErrorMessage "Failed to set $($entry.Name): $($_.Exception.Message)"
        }
    }
    # Record the values TM-WinCare wrote, so a second run of the same mode is
    # allowed while a policy changed by someone else still blocks changes.
    if (@($appliedRegistry).Count -gt 0 -and -not (Save-TMWindowsUpdateOwnedPolicies -Registry $appliedRegistry -TaskId $TaskId)) {
        Write-WarningMessage "Could not record the TM-WinCare policy snapshot. A later run may report these policies as centrally managed."
    }
    foreach ($entry in @($plan.Services)) {
        try {
            Stop-Service -Name $entry.Name -Force -ErrorAction Stop
            Set-Service -Name $entry.Name -StartupType $entry.StartMode -ErrorAction Stop
            Write-Success "Service $($entry.Name) stopped and set to $($entry.StartMode)"
        } catch {
            Write-ErrorMessage "Failed to update service $($entry.Name): $($_.Exception.Message)"
        }
    }
    foreach ($entry in @($plan.Tasks)) {
        try {
            Disable-ScheduledTask -TaskPath $entry.Path -TaskName $entry.Name -ErrorAction Stop | Out-Null
            Write-Success "Disabled task $($entry.Path)$($entry.Name)"
        } catch {
            Write-ErrorMessage "Failed to disable task $($entry.Path)$($entry.Name): $($_.Exception.Message)"
        }
    }

    $verify = Test-TMWindowsUpdatePlanApplied -Plan $plan -State (Get-TMWindowsUpdateState)
    if ($verify.Applied) {
        Write-Host "[+] verified: $TaskName applied and observed." -ForegroundColor Green
        return $true
    }
    foreach ($mismatch in ($verify.Mismatches -split ", ")) {
        Write-ErrorMessage "Mismatch: $mismatch"
    }
    Write-InfoMessage "Roll back with [7] Restore Windows Update Defaults (backup $backupId)."
    return $false
}

function Invoke-TMWindowsUpdateRecommended {
    return Invoke-TMWindowsUpdatePlan -Mode "Recommended" -TaskId "WU_RECOMMENDED" `
        -TaskName "Recommended Update Configuration" `
        -ImpactDescription "Keep automatic security updates enabled (AUOptions=4, NoAutoUpdate=0). A rollback snapshot is created first." `
        -RiskLevel "medium"
}

function Disable-TMWindowsAutomaticUpdates {
    Write-WarningMessage "Disabling automatic updates stops normal security and quality patch delivery until updates are restored."
    return Invoke-TMWindowsUpdatePlan -Mode "DisableAutomatic" -TaskId "WU_DISABLE_AUTO" `
        -TaskName "Disable Automatic Updates (Advanced)" `
        -ImpactDescription "Set NoAutoUpdate=1 and AUOptions=1. Automatic security updates stop until restored. A rollback snapshot is created first." `
        -RiskLevel "high"
}

function Disable-TMWindowsUpdateAdvanced {
    Write-WarningMessage "Disabling Windows Update stops normal security and quality patch delivery until updates are restored."
    return Invoke-TMWindowsUpdatePlan -Mode "Advanced" -TaskId "WU_DISABLE_ADVANCED" `
        -TaskName "Disable Windows Update (Temporary / High Risk)" `
        -ImpactDescription "Stop and disable wuauserv, BITS and UsoSvc, and disable the four Windows Update scheduled tasks. This is temporary; restore with [7]. No files are deleted." `
        -RiskLevel "high"
}

function Restore-TMWindowsUpdateDefaults {
    $backup = Get-TMWindowsUpdateBackup
    if ($null -eq $backup) {
        Write-WarningMessage "No TM-WinCare Windows Update backup found. Nothing to restore."
        return $false
    }

    Write-InfoMessage "Newest Windows Update backup: $($backup.Id) ($($backup.Description))"
    if (-not (Confirm-Action -TaskName "Restore Windows Update Defaults" -ImpactDescription "Roll back the registry, service and scheduled-task state captured in backup $($backup.Id)." -RiskLevel "high")) {
        Write-SkipMessage "Restore cancelled by user."
        return $false
    }

    if (-not (Invoke-TMRollback -BackupId $backup.Id)) {
        Write-ErrorMessage "Restore failed for backup $($backup.Id)."
        return $false
    }

    $state = Get-TMWindowsUpdateState
    Show-TMWindowsUpdateStateSummary -State $state

    $manifest = $null
    try {
        $manifest = Get-Content -Path (Join-Path $backup.Path "manifest.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    } catch {}
    if ($null -eq $manifest) {
        Write-ErrorMessage "Could not read the manifest for backup $($backup.Id); restore was not verified."
        return $false
    }

    $verify = Test-TMWindowsUpdateRestoreApplied -Manifest $manifest -State $state
    if (-not $verify.Applied) {
        foreach ($mismatch in ($verify.Mismatches -split ", ")) {
            Write-ErrorMessage "Mismatch: $mismatch"
        }
        Write-ErrorMessage "Restore verification failed for backup $($backup.Id)."
        return $false
    }

    # The recorded policies were just rolled back, so they are no longer ours.
    Clear-TMWindowsUpdateOwnedPolicies

    if ($backup.Path) {
        try { New-Item -ItemType File -Path (Join-Path $backup.Path ".restored") -Force | Out-Null } catch {}
    }
    Write-Host "[+] verified: Windows Update settings restored from $($backup.Id)." -ForegroundColor Green
    Write-InfoMessage "Restore returns only the values TM-WinCare changed; other settings were not touched."

    $remaining = @(Get-TMWindowsUpdateBackupCandidates)
    if ($remaining.Count -gt 0) {
        Write-InfoMessage "$($remaining.Count) older Windows Update snapshot(s) remain. Run [7] again to step further back."
    } else {
        Write-InfoMessage "No older Windows Update snapshots remain."
    }
    return $true
}

function Show-TMWindowsUpdateMenu {
    while ($true) {
        Write-Header "WINDOWS UPDATE MANAGER"
        Write-WarningMessage "Disabling updates stops security and quality patches. [7] restores the previous defaults."
        Write-Host "[1] Audit Windows Update Status"
        Write-Host "[2] Open Windows Update Settings"
        Write-Host "[3] Pause Updates / Manage Pause Period"
        Write-Host "[4] Recommended Update Configuration"
        Write-Host "[5] Disable Automatic Updates (Advanced)"
        Write-Host "[6] Disable Windows Update (Temporary / High Risk)"
        Write-Host "[7] Restore Windows Update Defaults"
        Write-Host "[8] View Policies, Services & Scheduled Tasks"
        Write-Host "[0] Back"
        $choice = [string](Read-Host "Enter your choice (0-8)")

        try {
            switch ($choice.Trim()) {
                "1" { Show-TMWindowsUpdateAudit }
                "2" {
                    Write-InfoMessage "Opening Windows Update settings. No changes made by TM-WinCare."
                    Start-Process "ms-settings:windowsupdate"
                }
                "3" { Invoke-TMWindowsUpdatePause }
                "4" { [void](Invoke-TMWindowsUpdateRecommended) }
                "5" { [void](Disable-TMWindowsAutomaticUpdates) }
                "6" { [void](Disable-TMWindowsUpdateAdvanced) }
                "7" { [void](Restore-TMWindowsUpdateDefaults) }
                "8" { Show-TMWindowsUpdateAudit }
                "0" { return }
                default { Write-WarningMessage "Please select between 0 and 8." }
            }
        } catch {
            Write-ErrorMessage "Action failed: $($_.Exception.Message)"
        }
    }
}
