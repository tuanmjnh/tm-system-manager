<# : batch script
@echo off
chcp 65001 >nul
setlocal
title TM-WinCare - Windows & Office License Management (IT Inventory)
set "PS_EXE=powershell.exe"
where pwsh.exe >nul 2>nul && set "PS_EXE=pwsh.exe"
%PS_EXE% -NoProfile -ExecutionPolicy Bypass -Command "$c=[System.IO.File]::ReadAllText('%~f0', [System.Text.Encoding]::UTF8); $i=$c.IndexOf('#_POWERSHELL_START_#'); Invoke-Expression $c.Substring($i)"
endlocal
exit /b
: end batch / begin powershell #>
#_POWERSHELL_START_#
# TM-WinCare - License and IT Inventory Tool
# TM-WinCare - Licensing Data Model
# Pure-data helpers for product-key decoding, masking, device identity and Office licenses.
# No UI, no external module dependencies: safe to concatenate into a single-file bundle.

function ConvertFrom-DigitalProductId {
    param (
        [byte[]]$DigitalProductId
    )
    if ($null -eq $DigitalProductId -or $DigitalProductId.Length -lt 67) { return $null }
    try {
        $bin = $DigitalProductId.Clone()
        $chars = "BCDFGHJKMPQRTVWXY2346789"
        $isWin8OrNewer = ([math]::Truncate($bin[66] / 6) -band 1)
        $bin[66] = ($bin[66] -band 0xF7) -bor (($isWin8OrNewer -band 2) * 4)

        $keyOutput = ""
        $last = 0
        for ($i = 24; $i -ge 0; $i--) {
            $cur = 0
            for ($j = 14; $j -ge 0; $j--) {
                $cur = $cur * 256
                $cur = $bin[$j + 52] + $cur
                $bin[$j + 52] = [math]::Truncate($cur / 24)
                $cur = $cur % 24
            }
            $keyOutput = $chars[$cur] + $keyOutput
            $last = $cur
        }

        if ($isWin8OrNewer -eq 1) {
            $keypart1 = $keyOutput.Substring(1, $last)
            $keypart2 = $keyOutput.Substring($last + 1, $keyOutput.Length - ($last + 1))
            $keyOutput = $keypart1 + "N" + $keypart2
        }

        return ($keyOutput -replace '(.{5})', '$1-').TrimEnd('-')
    } catch {
        return $null
    }
}

function Mask-ProductKey {
    param (
        [string]$Key
    )
    if ([string]::IsNullOrWhiteSpace($Key)) { return "" }
    $trimmed = $Key.Trim()
    $tail = if ($trimmed.Length -ge 5) { $trimmed.Substring($trimmed.Length - 5) } else { $trimmed }
    return "*****-*****-*****-*****-$tail"
}

function Test-PlaceholderIdentifier {
    param (
        [string]$Value
    )
    if ([string]::IsNullOrWhiteSpace($Value)) { return $true }
    $normalized = $Value.Trim().ToUpperInvariant()
    $placeholders = @("N/A", "NA", "UNKNOWN", "NONE", "DEFAULT STRING", "TO BE FILLED BY O.E.M.")
    if ($placeholders -contains $normalized) { return $true }
    # All-zero GUID or all-zero string, with or without separators.
    if ($normalized -match '^0{8}-0{4}-0{4}-0{4}-0{12}$' -or $normalized -match '^0+$') { return $true }
    return $false
}

function Get-TMDeviceIdentity {
    param (
        [string]$SystemUuid,
        [string]$BaseboardSerial,
        [string]$Manufacturer,
        [string]$Model,
        [string]$StatePath
    )

    $parsedUuid = [guid]::Empty
    if (-not (Test-PlaceholderIdentifier $SystemUuid) -and [guid]::TryParse($SystemUuid.Trim(), [ref]$parsedUuid) -and $parsedUuid -ne [guid]::Empty) {
        return [PSCustomObject]@{
            DeviceId = "UUID:" + $parsedUuid.ToString()
            Source   = "UUID"
        }
    }

    # The serial is the only hardware field unique per machine.
    if (-not (Test-PlaceholderIdentifier $BaseboardSerial)) {
        $fingerprint = @($BaseboardSerial, $Manufacturer, $Model) | ForEach-Object {
            if ($null -ne $_) { $_.Trim().ToLowerInvariant() } else { "" }
        }
        $sha = [System.Security.Cryptography.SHA256]::Create()
        try {
            $hashBytes = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes(($fingerprint -join "|")))
        } finally {
            $sha.Dispose()
        }
        $hex = [System.BitConverter]::ToString($hashBytes).Replace("-", "").ToLowerInvariant()
        return [PSCustomObject]@{
            DeviceId = "HW:$hex"
            Source   = "Hardware"
        }
    }

    $candidates = if ($StatePath) {
        @($StatePath)
    } else {
        @(
            (Join-Path $env:ProgramData "TM-WinCare\device-id.json"),
            # shortcut: ProgramData fallback to LOCALAPPDATA, upgrade if per-machine identity is required
            (Join-Path $env:LOCALAPPDATA "TM-WinCare\device-id.json")
        )
    }

    $deviceId = $null
    foreach ($path in $candidates) {
        if (Test-Path -LiteralPath $path) {
            try {
                $stored = (Get-Content -LiteralPath $path -Raw -ErrorAction Stop | ConvertFrom-Json).DeviceId
                if ($stored -is [string] -and $stored -match '^LOCAL:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$') {
                    $deviceId = $stored.ToLowerInvariant()
                }
            } catch {
                $deviceId = $null
            }
        }
        if (-not $deviceId) {
            $deviceId = "LOCAL:" + [guid]::NewGuid().ToString()
            try {
                $dir = Split-Path -Parent $path
                if (-not (Test-Path -LiteralPath $dir)) {
                    New-Item -ItemType Directory -Path $dir -Force -ErrorAction Stop | Out-Null
                }
                @{ DeviceId = $deviceId } | ConvertTo-Json -Compress | Set-Content -LiteralPath $path -Encoding ASCII -ErrorAction Stop
            } catch {
                $deviceId = $null
            }
        }
        if ($deviceId) { break }
    }

    return [PSCustomObject]@{
        DeviceId = $deviceId
        Source   = "Local"
    }
}

function ConvertFrom-OsppStatus {
    param (
        [string[]]$Text
    )

    $fieldMap = [ordered]@{
        'LICENSE NAME'                               = 'OfficeLicenseName'
        'LICENSE DESCRIPTION'                        = 'OfficeLicenseDescription'
        'LICENSE STATUS'                             = 'OfficeLicenseStatus'
        'ERROR CODE'                                 = 'OfficeErrorCode'
        'LAST 5 CHARACTERS OF INSTALLED PRODUCT KEY' = 'OfficePartialProductKey'
        'SKU ID'                                     = 'OfficeSkuId'
    }

    $records = @()
    $current = $null

    foreach ($chunk in $Text) {
        if ($null -eq $chunk) { continue }
        foreach ($line in ($chunk -split "`r?`n")) {
            $colon = $line.IndexOf(':')
            if ($colon -lt 1) { continue }
            $label = $line.Substring(0, $colon).Trim().ToUpperInvariant()
            if (-not $fieldMap.Contains($label)) { continue }
            $value = $line.Substring($colon + 1).Trim()

            if ($label -eq 'LICENSE NAME') {
                $current = [PSCustomObject][ordered]@{
                    OfficeLicenseName        = ''
                    OfficeLicenseDescription = ''
                    OfficeLicenseStatus      = ''
                    OfficeErrorCode          = ''
                    OfficePartialProductKey  = ''
                    OfficeSkuId              = ''
                }
                $records += $current
            }
            if ($null -eq $current) { continue }
            $current.($fieldMap[$label]) = $value
        }
    }

    return $records
}

function Resolve-OfficeKeyMatch {
    param (
        [string]$PartialKey,
        [string[]]$Candidates
    )

    $suffix = if ($null -eq $PartialKey) { '' } else { $PartialKey.Trim().ToUpperInvariant() }
    # Only the last five characters of a product key are ever published by ospp.
    if ($suffix.Length -gt 5) { $suffix = $suffix.Substring($suffix.Length - 5) }

    if ($null -eq $Candidates -or $Candidates.Count -eq 0 -or [string]::IsNullOrEmpty($suffix)) {
        return [PSCustomObject]@{
            Status  = 'Unavailable'
            Matches = @()
            FullKey = $null
        }
    }

    # Compare the candidate's own tail, never -like "*suffix": a malformed candidate must not match.
    # $keyMatches, not $matches: $Matches is the automatic variable -match writes into.
    $keyMatches = @($Candidates | Where-Object {
        $candidate = if ($null -eq $_) { '' } else { $_.Trim().ToUpperInvariant() }
        $candidate.Length -ge $suffix.Length -and $candidate.Substring($candidate.Length - $suffix.Length) -eq $suffix
    })

    if ($keyMatches.Count -eq 0) {
        return [PSCustomObject]@{
            Status  = 'NoCandidate'
            Matches = @()
            FullKey = $null
        }
    }
    if ($keyMatches.Count -eq 1) {
        return [PSCustomObject]@{
            Status  = 'Exact'
            Matches = $keyMatches
            FullKey = $keyMatches[0]
        }
    }

    return [PSCustomObject]@{
        Status  = 'Ambiguous'
        Matches = $keyMatches
        FullKey = $null
    }
}

function Get-TMOfficeLicenseRecords {
    param (
        [string]$OsppPath
    )

    $records = @()
    if ([string]::IsNullOrWhiteSpace($OsppPath) -or -not (Test-Path -LiteralPath $OsppPath)) {
        return ,$records
    }

    $output = $null
    try {
        $output = @(& cscript.exe //nologo $OsppPath /dstatusall 2>$null)
    } catch {
        $output = $null
    }

    # /dstatusall is unavailable on some builds; /dstatus still lists the installed keys.
    if (-not ($output -and (($output -join "`n") -match 'LICENSE NAME:'))) {
        try {
            $output = @(& cscript.exe //nologo $OsppPath /dstatus 2>$null)
        } catch {
            $output = $null
        }
    }
    if (-not $output) { return ,$records }

    $parsed = @(ConvertFrom-OsppStatus -Text $output)
    if ($parsed.Count -eq 0) { return ,$records }

    # Best-effort full keys: Office Registration stores the same DigitalProductId blob as Windows.
    $candidates = @()
    try {
        $registrationPaths = @(
            "HKLM:\SOFTWARE\Microsoft\Office\*\Registration\*",
            "HKLM:\SOFTWARE\Wow6432Node\Microsoft\Office\*\Registration\*"
        )
        foreach ($path in $registrationPaths) {
            foreach ($item in @(Get-ItemProperty -Path $path -ErrorAction SilentlyContinue)) {
                if (-not $item.DigitalProductId) { continue }
                $key = ConvertFrom-DigitalProductId -DigitalProductId $item.DigitalProductId
                if ($key -and ($candidates -notcontains $key)) { $candidates += $key }
            }
        }
    } catch {
        $candidates = @()
    }

    $installType = if ($OsppPath -match '\\root\\Office') { 'ClickToRun' } else { 'MSI' }

    $version = ''
    try {
        $version = [string](Get-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration' -Name 'VersionToReport' -ErrorAction Stop).VersionToReport
    } catch {
        $version = ''
    }

    foreach ($record in $parsed) {
        $match = Resolve-OfficeKeyMatch -PartialKey $record.OfficePartialProductKey -Candidates $candidates
        $productName = ($record.OfficeLicenseName -replace 'Office \d+, ', '' -replace ' edition', '' -replace 'Microsoft ', '').Trim()
        $records += [PSCustomObject][ordered]@{
            OfficeLicenseName        = $record.OfficeLicenseName
            OfficeLicenseDescription = $record.OfficeLicenseDescription
            OfficeLicenseStatus      = $record.OfficeLicenseStatus
            OfficeErrorCode          = $record.OfficeErrorCode
            OfficePartialProductKey  = $record.OfficePartialProductKey
            OfficeSkuId              = $record.OfficeSkuId
            OfficeProductName        = $productName
            OfficeProductId          = ''
            FullKeyCandidate         = if ($match.FullKey) { $match.FullKey } else { '' }
            FullKeySource            = if ($match.Status -eq 'Exact') { 'OfficeRegistration' } else { '' }
            FullKeyMatchStatus       = $match.Status
            OfficeInstallType        = $installType
            OfficeVersion            = $version
            OsppPath                 = $OsppPath
        }
    }

    return ,$records
}

function Get-TMCimSafe {
    param (
        [string]$ClassName,
        [string]$Filter
    )
    # CIM access must never abort an inventory scan: a missing class or provider degrades to an empty set.
    try {
        if ($Filter) {
            return @(Get-CimInstance -ClassName $ClassName -Filter $Filter -ErrorAction Stop)
        }
        return @(Get-CimInstance -ClassName $ClassName -ErrorAction Stop)
    } catch {
        return @()
    }
}

function Copy-TMDeepObject {
    param (
        [object]$InputObject
    )
    # JSON round-trip is the only dependency-free deep copy available in PowerShell 5.1.
    if ($null -eq $InputObject) { return $null }
    return ($InputObject | ConvertTo-Json -Depth 12 | ConvertFrom-Json)
}

function New-TMWindowsKeyCandidates {
    param (
        [string]$InstalledKey,
        [string]$BackupKey,
        [string]$OemKey,
        [object[]]$Licenses
    )

    $sources = @(
        [PSCustomObject]@{ KeySource = 'InstalledRegistry'; Key = $InstalledKey },
        [PSCustomObject]@{ KeySource = 'BackupProductKeyDefault'; Key = $BackupKey },
        [PSCustomObject]@{ KeySource = 'FirmwareOA3'; Key = $OemKey }
    )

    $licenseList = @($Licenses | Where-Object { $_ -and -not [string]::IsNullOrWhiteSpace([string]$_.PartialProductKey) })
    # Only an activated licence can make a candidate the current key; a stale unlicensed row must never win.
    $activatedList = @($licenseList | Where-Object { $_.LicenseStatus -eq 1 })
    $candidates = @()

    foreach ($source in $sources) {
        $key = if ($null -eq $source.Key) { '' } else { $source.Key.Trim() }
        # A candidate exists only when its source actually produced a value.
        if ([string]::IsNullOrWhiteSpace($key)) { continue }

        $suffix = if ($key.Length -ge 5) { $key.Substring($key.Length - 5).ToUpperInvariant() } else { $key.ToUpperInvariant() }
        $keyMatches = @($licenseList | Where-Object {
            ([string]$_.PartialProductKey).Trim().ToUpperInvariant() -eq $suffix
        })
        $activatedMatches = @($activatedList | Where-Object {
            ([string]$_.PartialProductKey).Trim().ToUpperInvariant() -eq $suffix
        })

        $confidence = if ($activatedList.Count -eq 0) {
            'Unknown'
        } elseif ($activatedMatches.Count -eq 1) {
            'Exact'
        } elseif ($activatedMatches.Count -gt 1) {
            'Ambiguous'
        } else {
            'NoMatch'
        }

        # Prefer the activated row for descriptive fields, but keep stale-row metadata when nothing is activated.
        $license = if ($activatedMatches.Count -ge 1) { $activatedMatches[0] } elseif ($keyMatches.Count -ge 1) { $keyMatches[0] } else { $null }
        $productName = ''
        if ($license) {
            $productName = if ($license.ProductName) { [string]$license.ProductName } elseif ($license.Name) { [string]$license.Name } else { '' }
        }

        $candidates += [PSCustomObject][ordered]@{
            KeySource             = $source.KeySource
            ProductName           = $productName
            Description           = if ($license -and $license.Description) { [string]$license.Description } else { '' }
            LicenseStatus         = if ($license -and $null -ne $license.LicenseStatus) { $license.LicenseStatus } else { '' }
            PartialProductKey     = $suffix
            FullKeyAvailable      = $true
            FullKey               = $key
            IsCurrentInstalledKey = ($confidence -eq 'Exact')
            MatchConfidence       = $confidence
            DetectionNotes        = 'Firmware (OA3) keys survive slmgr /upk; a registry key is not proof of the active license. Match is by the last five characters only.'
        }
    }

    return $candidates
}

function Get-TMInventorySnapshot {
    param (
        [string]$StatePath
    )

    $computerSystem = @(Get-TMCimSafe -ClassName 'Win32_ComputerSystem')
    $product        = @(Get-TMCimSafe -ClassName 'Win32_ComputerSystemProduct')
    $baseBoard      = @(Get-TMCimSafe -ClassName 'Win32_BaseBoard')
    $operatingSys   = @(Get-TMCimSafe -ClassName 'Win32_OperatingSystem')
    $licensingSvc   = @(Get-TMCimSafe -ClassName 'SoftwareLicensingService')
    $licProducts    = @(Get-TMCimSafe -ClassName 'SoftwareLicensingProduct' -Filter 'PartialProductKey IS NOT NULL')

    $computerSystem = if ($computerSystem.Count -gt 0) { $computerSystem[0] } else { $null }
    $product        = if ($product.Count -gt 0) { $product[0] } else { $null }
    $baseBoard      = if ($baseBoard.Count -gt 0) { $baseBoard[0] } else { $null }
    $operatingSys   = if ($operatingSys.Count -gt 0) { $operatingSys[0] } else { $null }
    $licensingSvc   = if ($licensingSvc.Count -gt 0) { $licensingSvc[0] } else { $null }

    $computerName = if ($env:COMPUTERNAME) { [string]$env:COMPUTERNAME } else { '' }
    $domain = if ($computerSystem -and $computerSystem.Domain) { [string]$computerSystem.Domain } else { '' }
    $systemUuid = if ($product -and $product.UUID) { [string]$product.UUID } else { '' }
    $baseboardManufacturer = if ($baseBoard -and $baseBoard.Manufacturer) { [string]$baseBoard.Manufacturer } else { '' }
    $baseboardModel = if ($baseBoard -and $baseBoard.Product) { [string]$baseBoard.Product } else { '' }
    $baseboardSerial = if ($baseBoard -and $baseBoard.SerialNumber) { [string]$baseBoard.SerialNumber } else { '' }
    $manufacturer = if ($computerSystem -and $computerSystem.Manufacturer) { [string]$computerSystem.Manufacturer } else { $baseboardManufacturer }
    $model = if ($computerSystem -and $computerSystem.Model) { [string]$computerSystem.Model } else { $baseboardModel }

    $caption = if ($operatingSys -and $operatingSys.Caption) { ([string]$operatingSys.Caption) -replace '^Microsoft\s+', '' } else { '' }
    $osVersion = if ($operatingSys -and $operatingSys.Version) { [string]$operatingSys.Version } else { '' }
    $osBuild = if ($operatingSys -and $operatingSys.BuildNumber) { [string]$operatingSys.BuildNumber } else { '' }
    $osArchitecture = if ($operatingSys -and $operatingSys.OSArchitecture) { [string]$operatingSys.OSArchitecture } else { '' }

    $installedKey = ''
    $registryProductName = ''
    try {
        $currentVersion = Get-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion' -ErrorAction Stop
        if ($currentVersion.ProductName) { $registryProductName = [string]$currentVersion.ProductName }
        if ($currentVersion.DigitalProductId) {
            $decoded = ConvertFrom-DigitalProductId -DigitalProductId $currentVersion.DigitalProductId
            if ($decoded) { $installedKey = [string]$decoded }
        }
    } catch {
        $installedKey = ''
    }

    $backupKey = ''
    try {
        $protection = Get-ItemProperty -Path 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SoftwareProtectionPlatform' -Name 'BackupProductKeyDefault' -ErrorAction Stop
        if ($protection.BackupProductKeyDefault) { $backupKey = [string]$protection.BackupProductKeyDefault }
    } catch {
        $backupKey = ''
    }

    $oemKey = if ($licensingSvc -and $licensingSvc.OA3xOriginalProductKey) { [string]$licensingSvc.OA3xOriginalProductKey } else { '' }

    # Same filter and Application ID as the legacy CheckLicense.ps1 gathering.
    $windowsLicenses = @($licProducts |
        Where-Object { $_.ApplicationID -eq '55c92734-d682-4d71-983e-d6ec3f16059f' } |
        Sort-Object LicenseStatus -Descending)
    $activeLicense = if ($windowsLicenses.Count -gt 0) { $windowsLicenses[0] } else { $null }

    $licenseStatus = if ($activeLicense -and $null -ne $activeLicense.LicenseStatus) { [int]$activeLicense.LicenseStatus } else { 0 }
    $licenseStatusText = if ($activeLicense) {
        if ($activeLicense.LicenseStatus -eq 1) { 'Activated' } else { 'Unactivated' }
    } else {
        'Unknown'
    }
    $partialProductKey = if ($activeLicense -and $activeLicense.PartialProductKey) { [string]$activeLicense.PartialProductKey } else { '' }
    $licenseName = if ($activeLicense -and $activeLicense.Name) { [string]$activeLicense.Name } else { '' }
    $licenseDescription = if ($activeLicense -and $activeLicense.Description) { [string]$activeLicense.Description } else { '' }
    # The service object often reports an empty channel; the licensed product carries the real value.
    $licenseChannel = if ($activeLicense -and $activeLicense.ProductKeyChannel) {
        [string]$activeLicense.ProductKeyChannel
    } elseif ($licensingSvc -and $licensingSvc.ProductKeyChannel) {
        [string]$licensingSvc.ProductKeyChannel
    } else {
        ''
    }
    $windowsProductName = if ($registryProductName) { $registryProductName } else { $caption }

    $identity = $null
    try {
        $identity = Get-TMDeviceIdentity -SystemUuid $systemUuid -BaseboardSerial $baseboardSerial -Manufacturer $baseboardManufacturer -Model $baseboardModel -StatePath $StatePath
    } catch {
        $identity = $null
    }
    if ($null -eq $identity) {
        $identity = [PSCustomObject]@{ DeviceId = ''; Source = '' }
    }

    $windowsKeys = @(New-TMWindowsKeyCandidates -InstalledKey $installedKey -BackupKey $backupKey -OemKey $oemKey -Licenses $windowsLicenses)

    $osppPath = ''
    try {
        $officeRoots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ }
        foreach ($root in $officeRoots) {
            foreach ($pattern in @('Microsoft Office\root\Office*\ospp.vbs', 'Microsoft Office\Office*\ospp.vbs')) {
                $hit = Get-ChildItem -Path (Join-Path $root $pattern) -ErrorAction SilentlyContinue | Select-Object -First 1
                if ($hit) { $osppPath = $hit.FullName; break }
            }
            if ($osppPath) { break }
        }
    } catch {
        $osppPath = ''
    }

    $officeLicenses = @()
    if ($osppPath) {
        try {
            $officeLicenses = Get-TMOfficeLicenseRecords -OsppPath $osppPath
        } catch {
            $officeLicenses = @()
        }
    }

    $hardware = [PSCustomObject][ordered]@{
        ComputerName          = $computerName
        Domain                = $domain
        Manufacturer          = $manufacturer
        Model                 = $model
        SystemUuid            = $systemUuid
        BaseboardManufacturer = $baseboardManufacturer
        BaseboardModel        = $baseboardModel
        BaseboardSerial       = $baseboardSerial
    }

    $os = [PSCustomObject][ordered]@{
        Caption      = $caption
        Version      = $osVersion
        Build        = $osBuild
        Architecture = $osArchitecture
    }

    # Flat device+license block: New-TMSyncPayload ships Windows as-is, and the sheet maps these names.
    $windows = [PSCustomObject][ordered]@{
        ComputerName          = $computerName
        Domain                = $domain
        Manufacturer          = $manufacturer
        Model                 = $model
        SystemUuid            = $systemUuid
        BaseboardManufacturer = $baseboardManufacturer
        BaseboardModel        = $baseboardModel
        BaseboardSerial       = $baseboardSerial
        ProductName           = $windowsProductName
        Version               = $osVersion
        Build                 = $osBuild
        Architecture          = $osArchitecture
        LicenseStatus         = $licenseStatus
        LicenseStatusText     = $licenseStatusText
        LicenseChannel        = $licenseChannel
        LicenseName           = $licenseName
        LicenseDescription    = $licenseDescription
        PartialProductKey     = $partialProductKey
        Keys                  = $windowsKeys
    }

    return [PSCustomObject][ordered]@{
        ScanId         = [guid]::NewGuid().ToString()
        ScannedAt      = (Get-Date).ToString('o')
        DeviceIdentity = $identity
        Hardware       = $hardware
        Os             = $os
        Windows        = $windows
        WindowsKeys    = $windowsKeys
        OfficeLicenses = $officeLicenses
    }
}

function Protect-TMInventoryCopy {
    param (
        [object]$Snapshot,
        [bool]$IncludeFullKeys
    )
    $copy = Copy-TMDeepObject -InputObject $Snapshot
    if ($null -eq $copy -or $IncludeFullKeys) { return $copy }

    foreach ($collection in @($copy.WindowsKeys, $copy.Windows.Keys)) {
        foreach ($item in @($collection)) {
            if ($null -ne $item -and $item.PSObject.Properties['FullKey']) {
                $item.FullKey = Mask-ProductKey -Key ([string]$item.FullKey)
            }
        }
    }
    foreach ($record in @($copy.OfficeLicenses)) {
        if ($null -ne $record -and $record.PSObject.Properties['FullKeyCandidate']) {
            $record.FullKeyCandidate = Mask-ProductKey -Key ([string]$record.FullKeyCandidate)
        }
    }
    return $copy
}

function New-TMSyncPayload {
    param (
        [object]$Snapshot,
        [string]$RequestId,
        [switch]$IncludeFullKeys
    )

    if ([string]::IsNullOrWhiteSpace($RequestId)) { $RequestId = [guid]::NewGuid().ToString() }

    # Protect-TMInventoryCopy deep-copies first, so masking never mutates the caller's snapshot.
    $copy = Protect-TMInventoryCopy -Snapshot $Snapshot -IncludeFullKeys ([bool]$IncludeFullKeys)
    $windows = $copy.Windows
    $officeLicenses = @($copy.OfficeLicenses)

    return [ordered]@{
        schemaVersion = 2
        requestId     = $RequestId
        clientVersion = $(if ($global:TM_CONFIG) { $global:TM_CONFIG.version } else { '1.4.0' })
        secretPin     = $env:TM_WINCARE_PIN
        device        = [ordered]@{ deviceId = $Snapshot.DeviceIdentity.DeviceId; computerName = $Snapshot.Hardware.ComputerName }
        scan          = [ordered]@{ scanId = $Snapshot.ScanId; scannedAt = $Snapshot.ScannedAt }
        inventory     = [ordered]@{ windows = $windows; officeLicenses = @($officeLicenses) }
        options       = [ordered]@{ updateDeviceRow = $true; appendScanHistory = $true; includeFullKeys = [bool]$IncludeFullKeys }
    }
}

function Export-TMInventorySnapshot {
    param (
        [object]$Snapshot,
        [Parameter(Mandatory)]
        [ValidateSet('CSV', 'JSON', 'TXT')]
        [string]$Format,
        [string]$Path,
        [switch]$IncludeFullKeys
    )

    if ($null -eq $Snapshot) { throw 'Export-TMInventorySnapshot requires -Snapshot.' }
    if ([string]::IsNullOrWhiteSpace($Path)) { throw 'Export-TMInventorySnapshot requires -Path.' }
    $directory = Split-Path -Parent $Path
    if ($directory -and -not (Test-Path -LiteralPath $directory)) {
        New-Item -ItemType Directory -Path $directory -Force | Out-Null
    }

    $copy = Protect-TMInventoryCopy -Snapshot $Snapshot -IncludeFullKeys ([bool]$IncludeFullKeys)

    switch ($Format) {
        'JSON' {
            $copy | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $Path -Encoding UTF8
        }
        'CSV' {
            # Record-per-row: one row per Windows candidate plus one per Office record, discriminated by RecordType.
            $csvColumns = @(
                'RecordType', 'ScanId', 'ScannedAt', 'DeviceId', 'ComputerName', 'KeySource',
                'ProductName', 'LicenseName', 'Description', 'LicenseStatus', 'PartialProductKey',
                'FullKeyAvailable', 'FullKey', 'IsCurrentInstalledKey', 'MatchConfidence', 'SkuId',
                'InstallType', 'Version', 'DetectionNotes'
            )
            $rows = @()
            $scanId = [string]$copy.ScanId
            $scannedAt = [string]$copy.ScannedAt
            $deviceId = [string]$copy.DeviceIdentity.DeviceId
            $computerName = [string]$copy.Hardware.ComputerName

            foreach ($candidate in @($copy.Windows.Keys)) {
                if ($null -eq $candidate) { continue }
                $rows += [PSCustomObject][ordered]@{
                    RecordType            = 'Windows'
                    ScanId                = $scanId
                    ScannedAt             = $scannedAt
                    DeviceId              = $deviceId
                    ComputerName          = $computerName
                    KeySource             = [string]$candidate.KeySource
                    ProductName           = [string]$candidate.ProductName
                    LicenseName           = ''
                    Description           = [string]$candidate.Description
                    LicenseStatus         = $candidate.LicenseStatus
                    PartialProductKey     = [string]$candidate.PartialProductKey
                    FullKeyAvailable      = $candidate.FullKeyAvailable
                    FullKey               = [string]$candidate.FullKey
                    IsCurrentInstalledKey = $candidate.IsCurrentInstalledKey
                    MatchConfidence       = [string]$candidate.MatchConfidence
                    SkuId                 = ''
                    InstallType           = ''
                    Version               = ''
                    DetectionNotes        = [string]$candidate.DetectionNotes
                }
            }
            foreach ($record in @($copy.OfficeLicenses)) {
                if ($null -eq $record) { continue }
                $rows += [PSCustomObject][ordered]@{
                    RecordType            = 'Office'
                    ScanId                = $scanId
                    ScannedAt             = $scannedAt
                    DeviceId              = $deviceId
                    ComputerName          = $computerName
                    KeySource             = [string]$record.FullKeySource
                    ProductName           = [string]$record.OfficeProductName
                    LicenseName           = [string]$record.OfficeLicenseName
                    Description           = [string]$record.OfficeLicenseDescription
                    LicenseStatus         = [string]$record.OfficeLicenseStatus
                    PartialProductKey     = [string]$record.OfficePartialProductKey
                    FullKeyAvailable      = [bool]$record.FullKeyCandidate
                    FullKey               = [string]$record.FullKeyCandidate
                    IsCurrentInstalledKey = $false
                    MatchConfidence       = [string]$record.FullKeyMatchStatus
                    SkuId                 = [string]$record.OfficeSkuId
                    InstallType           = [string]$record.OfficeInstallType
                    Version               = [string]$record.OfficeVersion
                    DetectionNotes        = ''
                }
            }
            if ($rows.Count -eq 0) {
                # A zero-row Export-Csv writes a zero-byte file; emit the header so the file stays readable.
                $header = ($csvColumns | ForEach-Object { '"' + $_ + '"' }) -join ','
                Set-Content -LiteralPath $Path -Value $header -Encoding UTF8
            } else {
                $rows | Export-Csv -Path $Path -NoTypeInformation -Encoding UTF8
            }
        }
        'TXT' {
            $lines = New-Object System.Collections.Generic.List[string]
            $lines.Add('TM-WinCare Inventory Snapshot')
            $lines.Add(('Scan ID          : {0}' -f $copy.ScanId))
            $lines.Add(('Scanned At       : {0}' -f $copy.ScannedAt))
            $lines.Add(('Device ID        : {0} ({1})' -f $copy.DeviceIdentity.DeviceId, $copy.DeviceIdentity.Source))
            $lines.Add(('Full keys        : {0}' -f $(if ($IncludeFullKeys) { 'included' } else { 'masked' })))
            $lines.Add('')
            $lines.Add('[Hardware]')
            $lines.Add(('  Computer Name : {0}' -f $copy.Hardware.ComputerName))
            $lines.Add(('  Domain        : {0}' -f $copy.Hardware.Domain))
            $lines.Add(('  Manufacturer  : {0}' -f $copy.Hardware.Manufacturer))
            $lines.Add(('  Model         : {0}' -f $copy.Hardware.Model))
            $lines.Add(('  System UUID   : {0}' -f $copy.Hardware.SystemUuid))
            $lines.Add(('  Baseboard     : {0} {1} / {2}' -f $copy.Hardware.BaseboardManufacturer, $copy.Hardware.BaseboardModel, $copy.Hardware.BaseboardSerial))
            $lines.Add('')
            $lines.Add('[Operating System]')
            $lines.Add(('  Caption       : {0}' -f $copy.Os.Caption))
            $lines.Add(('  Version/Build : {0} / {1} ({2})' -f $copy.Os.Version, $copy.Os.Build, $copy.Os.Architecture))
            $lines.Add('')
            $lines.Add('[Windows License]')
            $lines.Add(('  Product       : {0}' -f $copy.Windows.ProductName))
            $lines.Add(('  Status        : {0} ({1})' -f $copy.Windows.LicenseStatusText, $copy.Windows.LicenseStatus))
            $lines.Add(('  Channel       : {0}' -f $copy.Windows.LicenseChannel))
            $lines.Add(('  Partial Key   : {0}' -f $copy.Windows.PartialProductKey))
            $lines.Add('  Candidates    :')
            foreach ($candidate in @($copy.Windows.Keys)) {
                if ($null -eq $candidate) { continue }
                $lines.Add(('    [{0}] {1} | current={2} | confidence={3}' -f $candidate.KeySource, $candidate.FullKey, $candidate.IsCurrentInstalledKey, $candidate.MatchConfidence))
                $lines.Add(('      {0}' -f $candidate.DetectionNotes))
            }
            $lines.Add('')
            $lines.Add('[Office Licenses]')
            if (@($copy.OfficeLicenses).Count -eq 0) {
                $lines.Add('  (none detected)')
            }
            $index = 0
            foreach ($record in @($copy.OfficeLicenses)) {
                if ($null -eq $record) { continue }
                $index++
                $lines.Add(('  {0}. {1}' -f $index, $record.OfficeLicenseName))
                $lines.Add(('     Status: {0} | Partial: {1} | Full: {2} | Match: {3}' -f $record.OfficeLicenseStatus, $record.OfficePartialProductKey, $record.FullKeyCandidate, $record.FullKeyMatchStatus))
                $lines.Add(('     SKU: {0} | {1} | {2}' -f $record.OfficeSkuId, $record.OfficeInstallType, $record.OfficeVersion))
            }
            Set-Content -LiteralPath $Path -Value $lines -Encoding UTF8
        }
    }

    return $Path
}

# TM-WinCare - Windows & Microsoft Office Activation Module
# Allows activating Windows and Office using genuine 25-character product keys
# Adheres to Section 3.2 & Section 11 of TM-WinCare-Architecture-v1.2.md

# Lightweight fallbacks for standalone execution
if (-not (Get-Command "Assert-Admin" -ErrorAction SilentlyContinue)) {
    function Assert-Admin { param($Action) return ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }
}
if (-not (Get-Command "Confirm-Action" -ErrorAction SilentlyContinue)) {
    function Confirm-Action { param($TaskName, $ImpactDescription, $RiskLevel) Write-Host "`nConfirm $TaskName? (Y/N): " -ForegroundColor Yellow -NoNewline; return ((Read-Host).Trim().ToUpper() -eq 'Y') }
}
if (-not (Get-Command "Write-Header" -ErrorAction SilentlyContinue)) {
    function Write-Header { param($Title) Write-Host "`n================ $Title ================" -ForegroundColor Cyan }
}
if (-not (Get-Command "Write-SubHeader" -ErrorAction SilentlyContinue)) {
    function Write-SubHeader { param($Title) Write-Host "`n--- $Title ---" -ForegroundColor Yellow }
}
if (-not (Get-Command "Write-Success" -ErrorAction SilentlyContinue)) {
    function Write-Success { param($Msg) Write-Host "[+] $Msg" -ForegroundColor Green }
}
if (-not (Get-Command "Write-InfoMessage" -ErrorAction SilentlyContinue)) {
    function Write-InfoMessage { param($Msg) Write-Host "[*] $Msg" -ForegroundColor Cyan }
}
if (-not (Get-Command "Write-WarningMessage" -ErrorAction SilentlyContinue)) {
    function Write-WarningMessage { param($Msg) Write-Host "[!] $Msg" -ForegroundColor Yellow }
}
if (-not (Get-Command "Write-ErrorMessage" -ErrorAction SilentlyContinue)) {
    function Write-ErrorMessage { param($Msg) Write-Host "[-] $Msg" -ForegroundColor Red }
}
if (-not (Get-Command "Write-SkipMessage" -ErrorAction SilentlyContinue)) {
    function Write-SkipMessage { param($Msg) Write-Host "[~] $Msg" -ForegroundColor DarkGray }
}
if (-not (Get-Command "Pause-Screen" -ErrorAction SilentlyContinue)) {
    function Pause-Screen { Write-Host "`nPress Enter to continue..." -ForegroundColor DarkGray; [void][Console]::ReadLine() }
}
if (-not (Get-Command "Write-TMLog" -ErrorAction SilentlyContinue)) {
    function Write-TMLog { param($TaskId, $TaskName, $Status, $Message) }
}
if (-not (Get-Command "Handle-TMException" -ErrorAction SilentlyContinue)) {
    function Handle-TMException { param($TaskId, $TaskName, $Exception) Write-Host "Error: $($Exception.Message)" -ForegroundColor Red }
}

function Find-OfficeOsppPath {
    <#
    .SYNOPSIS
        Locates the Microsoft Office Software Protection Platform script (ospp.vbs).
        Checks Click-To-Run and standard installations across 64-bit and 32-bit directories.
    #>
    $candidatePaths = @(
        # Office 2016 / 2019 / 2021 / 2024 / Microsoft 365 (Click-To-Run & MSI)
        (Join-Path $env:ProgramFiles "Microsoft Office\root\Office16\OSPP.VBS"),
        (Join-Path ${env:ProgramFiles(x86)} "Microsoft Office\root\Office16\OSPP.VBS"),
        (Join-Path $env:ProgramFiles "Microsoft Office\Office16\OSPP.VBS"),
        (Join-Path ${env:ProgramFiles(x86)} "Microsoft Office\Office16\OSPP.VBS"),

        # Office 2013 (v15)
        (Join-Path $env:ProgramFiles "Microsoft Office\root\Office15\OSPP.VBS"),
        (Join-Path ${env:ProgramFiles(x86)} "Microsoft Office\root\Office15\OSPP.VBS"),
        (Join-Path $env:ProgramFiles "Microsoft Office\Office15\OSPP.VBS"),
        (Join-Path ${env:ProgramFiles(x86)} "Microsoft Office\Office15\OSPP.VBS"),

        # Office 2010 (v14)
        (Join-Path $env:ProgramFiles "Microsoft Office\Office14\OSPP.VBS"),
        (Join-Path ${env:ProgramFiles(x86)} "Microsoft Office\Office14\OSPP.VBS")
    )

    foreach ($path in $candidatePaths) {
        if ($path -and (Test-Path $path)) {
            return $path
        }
    }

    # Fallback registry scan if installed in custom directory
    $regPaths = @(
        "HKLM:\SOFTWARE\Microsoft\Office\ClickToRun\Configuration",
        "HKLM:\SOFTWARE\Microsoft\Office\16.0\Common\InstallRoot",
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Office\16.0\Common\InstallRoot",
        "HKLM:\SOFTWARE\Microsoft\Office\15.0\Common\InstallRoot",
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Office\15.0\Common\InstallRoot"
    )

    foreach ($rp in $regPaths) {
        if (Test-Path $rp) {
            $val = (Get-ItemProperty -Path $rp -ErrorAction SilentlyContinue).Path
            if ($val) {
                $testOspp = Join-Path $val "OSPP.VBS"
                if (Test-Path $testOspp) { return $testOspp }
                $testRootOspp = Join-Path $val "root\Office16\OSPP.VBS"
                if (Test-Path $testRootOspp) { return $testRootOspp }
            }
        }
    }

    return $null
}

function Format-ProductKey {
    param ([string]$RawKey)
    if ([string]::IsNullOrWhiteSpace($RawKey)) { return $null }
    $clean = ($RawKey.Trim().ToUpper() -replace '[^A-Z0-9]', '')
    if ($clean.Length -ne 25) { return $null }
    return ($clean -replace '(.{5})', '$1-').TrimEnd('-')
}

function Invoke-WindowsKeyActivation {
    <#
    .SYNOPSIS
        Installs a 25-character Windows product key and activates Windows online.
    #>
    if (-not (Assert-Admin "activate Windows with product key")) {
        Pause-Screen
        return
    }

    Write-Header -Title "ACTIVATE WINDOWS WITH PRODUCT KEY"
    Write-InfoMessage "Using Microsoft Windows Software Licensing Management (slmgr.vbs)..."

    # Display current Windows edition and license status
    try {
        $os = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
        Write-Host " Operating System : $($os.Caption)" -ForegroundColor Cyan
        Write-Host " Version / Build  : $($os.Version) (Build $($os.BuildNumber))" -ForegroundColor Gray
    } catch {}

    Write-Host "`nChecking current activation status..." -ForegroundColor Gray
    try {
        $statusOutput = & cscript.exe //nologo "$env:SystemRoot\System32\slmgr.vbs" /dli 2>&1
        $statusOutput | ForEach-Object { Write-Host "   $_" -ForegroundColor DarkGray }
    } catch {}

    Write-Host ""
    Write-Host "---------------------------------------------------------" -ForegroundColor DarkGray
    Write-Host " Enter 25-character Windows Product Key" -ForegroundColor Yellow
    Write-Host " Format: XXXXX-XXXXX-XXXXX-XXXXX-XXXXX" -ForegroundColor DarkGray
    Write-Host " (Hyphens are optional; you can paste directly)" -ForegroundColor DarkGray
    Write-Host " Key: " -ForegroundColor Cyan -NoNewline
    $inputKey = Read-Host

    $formattedKey = Format-ProductKey -RawKey $inputKey
    if (-not $formattedKey) {
        Write-ErrorMessage "Invalid Product Key format. A valid Windows key must consist of exactly 25 alphanumeric characters."
        Pause-Screen
        return
    }

    $maskedKey = $formattedKey.Substring(0, 5) + "-XXXXX-XXXXX-XXXXX-" + $formattedKey.Substring(24, 5)
    Write-Host ""
    Write-InfoMessage "Product Key to install: $maskedKey"

    $confirmed = Confirm-Action -TaskName "Activate Windows" -ImpactDescription "Install product key ($maskedKey) and connect to Microsoft Activation Servers to activate this Windows PC." -RiskLevel "medium"
    if (-not $confirmed) {
        Write-SkipMessage "Windows activation cancelled."
        Pause-Screen
        return
    }

    Write-SubHeader "STEP 1/2: INSTALLING PRODUCT KEY (slmgr.vbs /ipk)"
    try {
        $ipkResult = & cscript.exe //nologo "$env:SystemRoot\System32\slmgr.vbs" /ipk $formattedKey 2>&1
        $ipkText = ($ipkResult | Out-String).Trim()
        Write-Host $ipkText -ForegroundColor White

        if ($ipkText -match "Error" -or $ipkText -match "0x") {
            Write-ErrorMessage "Failed to install product key: $ipkText"
            Write-TMLog -TaskId "ACT_WIN_IPK" -TaskName "Install Windows Key" -Status "Failed" -Message "Error installing key: $maskedKey"
            Pause-Screen
            return
        }
        Write-Success "Product key installed successfully into Windows licensing store."
        Write-TMLog -TaskId "ACT_WIN_IPK" -TaskName "Install Windows Key" -Status "Success" -Message "Key installed: $maskedKey"
    } catch {
        Handle-TMException -TaskId "ACT_WIN_IPK" -TaskName "Install Windows Key" -Exception $_.Exception
        Pause-Screen
        return
    }

    Write-SubHeader "STEP 2/2: ONLINE ACTIVATION (slmgr.vbs /ato)"
    try {
        $atoResult = & cscript.exe //nologo "$env:SystemRoot\System32\slmgr.vbs" /ato 2>&1
        $atoText = ($atoResult | Out-String).Trim()
        Write-Host $atoText -ForegroundColor White

        if ($atoText -match "Product activated successfully" -or $atoText -match "thành công" -or $atoText -notmatch "Error") {
            Write-Success "WINDOWS HAS BEEN ACTIVATED SUCCESSFULLY!"
            Write-TMLog -TaskId "ACT_WIN_ATO" -TaskName "Activate Windows" -Status "Success" -Message "Activated with $maskedKey"
        } else {
            Write-WarningMessage "Activation server returned: $atoText"
            Write-TMLog -TaskId "ACT_WIN_ATO" -TaskName "Activate Windows" -Status "Warning" -Message "$atoText"
        }

        # Check expiration date (/xpr)
        Write-Host "`nDetailed Activation Expiration Status:" -ForegroundColor Cyan
        $xprResult = & cscript.exe //nologo "$env:SystemRoot\System32\slmgr.vbs" /xpr 2>&1
        $xprResult | ForEach-Object { Write-Host "   $_" -ForegroundColor Green }
    } catch {
        Handle-TMException -TaskId "ACT_WIN_ATO" -TaskName "Activate Windows" -Exception $_.Exception
    }

    Pause-Screen
}

function Invoke-OfficeKeyActivation {
    <#
    .SYNOPSIS
        Installs a 25-character Office product key and activates Microsoft Office via ospp.vbs.
    #>
    if (-not (Assert-Admin "activate Microsoft Office with product key")) {
        Pause-Screen
        return
    }

    Write-Header -Title "ACTIVATE MICROSOFT OFFICE WITH PRODUCT KEY"
    Write-InfoMessage "Scanning system for Microsoft Office Software Protection Platform (ospp.vbs)..."

    $ospp = Find-OfficeOsppPath
    if (-not $ospp) {
        Write-WarningMessage "Could not automatically locate 'ospp.vbs' in standard Microsoft Office folders."
        Write-Host " Enter custom path to ospp.vbs (or directory containing ospp.vbs): " -ForegroundColor Cyan -NoNewline
        $customPath = Read-Host
        if ($customPath -and (Test-Path $customPath)) {
            if ($customPath -like "*ospp.vbs*") {
                $ospp = $customPath
            } else {
                $testInDir = Join-Path $customPath "ospp.vbs"
                if (Test-Path $testInDir) { $ospp = $testInDir }
            }
        }
    }

    if (-not $ospp -or -not (Test-Path $ospp)) {
        Write-ErrorMessage "Microsoft Office installation script (ospp.vbs) not found."
        Write-Host " Please ensure Microsoft Office (2010, 2013, 2016, 2019, 2021, 2024 or 365) is installed on this PC." -ForegroundColor Yellow
        Pause-Screen
        return
    }

    Write-Success "Detected Office Licensing Script: $ospp"

    Write-Host "`nQuerying current Office license status..." -ForegroundColor Gray
    try {
        $curStatus = & cscript.exe //nologo $ospp /dstatus 2>&1
        $curStatus | ForEach-Object { Write-Host "   $_" -ForegroundColor DarkGray }
    } catch {}

    Write-Host ""
    Write-Host "---------------------------------------------------------" -ForegroundColor DarkGray
    Write-Host " Enter 25-character Microsoft Office Product Key" -ForegroundColor Yellow
    Write-Host " Format: XXXXX-XXXXX-XXXXX-XXXXX-XXXXX" -ForegroundColor DarkGray
    Write-Host " (Hyphens are optional; you can paste directly)" -ForegroundColor DarkGray
    Write-Host " Key: " -ForegroundColor Cyan -NoNewline
    $inputKey = Read-Host

    $formattedKey = Format-ProductKey -RawKey $inputKey
    if (-not $formattedKey) {
        Write-ErrorMessage "Invalid Product Key format. A valid Office key must consist of exactly 25 alphanumeric characters."
        Pause-Screen
        return
    }

    $maskedKey = $formattedKey.Substring(0, 5) + "-XXXXX-XXXXX-XXXXX-" + $formattedKey.Substring(24, 5)
    Write-Host ""
    Write-InfoMessage "Office Product Key to install: $maskedKey"

    $confirmed = Confirm-Action -TaskName "Activate Microsoft Office" -ImpactDescription "Install product key ($maskedKey) via ospp.vbs and activate Office." -RiskLevel "medium"
    if (-not $confirmed) {
        Write-SkipMessage "Office activation cancelled."
        Pause-Screen
        return
    }

    Write-SubHeader "STEP 1/2: INSTALLING OFFICE PRODUCT KEY (/inpkey)"
    try {
        $inpResult = & cscript.exe //nologo $ospp /inpkey:$formattedKey 2>&1
        $inpText = ($inpResult | Out-String).Trim()
        Write-Host $inpText -ForegroundColor White

        if ($inpText -match "<Product key installation successful>") {
            Write-Success "Office product key successfully installed!"
            Write-TMLog -TaskId "ACT_OFF_INPKEY" -TaskName "Install Office Key" -Status "Success" -Message "Key installed: $maskedKey"
        } else {
            Write-WarningMessage "Notice from ospp.vbs: $inpText"
            Write-TMLog -TaskId "ACT_OFF_INPKEY" -TaskName "Install Office Key" -Status "Warning" -Message "$inpText"
        }
    } catch {
        Handle-TMException -TaskId "ACT_OFF_INPKEY" -TaskName "Install Office Key" -Exception $_.Exception
        Pause-Screen
        return
    }

    Write-SubHeader "STEP 2/2: ACTIVATING OFFICE ONLINE (/act)"
    try {
        $actResult = & cscript.exe //nologo $ospp /act 2>&1
        $actText = ($actResult | Out-String).Trim()
        Write-Host $actText -ForegroundColor White

        if ($actText -match "<Product activation successful>") {
            Write-Success "MICROSOFT OFFICE HAS BEEN ACTIVATED SUCCESSFULLY!"
            Write-TMLog -TaskId "ACT_OFF_ACT" -TaskName "Activate Office" -Status "Success" -Message "Activated successfully with $maskedKey"
        } else {
            Write-WarningMessage "Office activation result: $actText"
            Write-TMLog -TaskId "ACT_OFF_ACT" -TaskName "Activate Office" -Status "Warning" -Message "$actText"
        }

        # Show updated status
        Write-Host "`nUpdated Office License Status (/dstatus):" -ForegroundColor Cyan
        $newStatus = & cscript.exe //nologo $ospp /dstatus 2>&1
        $newStatus | ForEach-Object {
            if ($_ -match "LICENSE STATUS:\s+---LICENSED---") {
                Write-Host "   $_" -ForegroundColor Green
            } else {
                Write-Host "   $_" -ForegroundColor Gray
            }
        }
    } catch {
        Handle-TMException -TaskId "ACT_OFF_ACT" -TaskName "Activate Office" -Exception $_.Exception
    }

    Pause-Screen
}

function Show-WindowsActivationDetailedStatus {
    Write-SubHeader "WINDOWS DETAILED ACTIVATION STATUS"
    Write-InfoMessage "Querying Windows licensing status via slmgr.vbs..."
    try {
        Write-Host "--> Detailed License Information (/dli):" -ForegroundColor Cyan
        & cscript.exe //nologo "$env:SystemRoot\System32\slmgr.vbs" /dli 2>&1 | ForEach-Object {
            Write-Host "   $_" -ForegroundColor White
        }

        Write-Host "`n--> Expiration Date Status (/xpr):" -ForegroundColor Cyan
        & cscript.exe //nologo "$env:SystemRoot\System32\slmgr.vbs" /xpr 2>&1 | ForEach-Object {
            Write-Host "   $_" -ForegroundColor Green
        }
    } catch {
        Write-ErrorMessage "Failed to query slmgr.vbs: $($_.Exception.Message)"
    }
    Pause-Screen
}

function Show-OfficeActivationDetailedStatus {
    Write-SubHeader "MICROSOFT OFFICE DETAILED ACTIVATION STATUS"
    $ospp = Find-OfficeOsppPath
    if (-not $ospp) {
        Write-ErrorMessage "Microsoft Office ospp.vbs not found on this system."
        Pause-Screen
        return
    }

    Write-InfoMessage "Querying Office license status via: $ospp (/dstatus)..."
    try {
        & cscript.exe //nologo $ospp /dstatus 2>&1 | ForEach-Object {
            if ($_ -match "LICENSE STATUS:\s+---LICENSED---") {
                Write-Host "   $_" -ForegroundColor Green
            } elseif ($_ -match "ERROR CODE:" -or $_ -match "LICENSE STATUS:\s+---NOTIFICATIONS---") {
                Write-Host "   $_" -ForegroundColor Yellow
            } else {
                Write-Host "   $_" -ForegroundColor Gray
            }
        }
    } catch {
        Write-ErrorMessage "Failed to execute ospp.vbs: $($_.Exception.Message)"
    }
    Pause-Screen
}

function Invoke-UninstallOfficeKey {
    if (-not (Assert-Admin "uninstall Office product key")) {
        Pause-Screen
        return $false
    }

    Write-SubHeader "UNINSTALL OBSOLETE OFFICE PRODUCT KEY (/unpkey)"
    $ospp = Find-OfficeOsppPath
    if (-not $ospp) {
        Write-ErrorMessage "Microsoft Office ospp.vbs not found."
        Pause-Screen
        return $false
    }

    $records = Get-TMOfficeLicenseRecords -OsppPath $ospp
    $recordCount = @($records).Count
    if ($recordCount -eq 0) {
        Write-InfoMessage "No installed Office product keys detected; there is nothing to remove."
        Pause-Screen
        return $false
    }

    # /unpkey accepts only the last five characters, so a duplicated suffix is not safe to remove.
    $suffixCounts = @{}
    foreach ($record in $records) {
        $recordSuffix = ([string]$record.OfficePartialProductKey).Trim().ToUpperInvariant()
        if ($recordSuffix) { $suffixCounts[$recordSuffix] = 1 + [int]$suffixCounts[$recordSuffix] }
    }

    Write-InfoMessage "Installed Office product keys:"
    for ($i = 0; $i -lt $recordCount; $i++) {
        $record = $records[$i]
        $recordSuffix = ([string]$record.OfficePartialProductKey).Trim().ToUpperInvariant()
        $suffixLabel = if ($recordSuffix) { $recordSuffix } else { '(none)' }
        if ($recordSuffix -and $suffixCounts[$recordSuffix] -gt 1) { $suffixLabel += ' [AMBIGUOUS]' }
        Write-Host ("   [{0}] {1}" -f ($i + 1), $record.OfficeLicenseName) -ForegroundColor Cyan
        Write-Host ("       SKU: {0} | Status: {1} | Suffix: {2}" -f $record.OfficeSkuId, $record.OfficeLicenseStatus, $suffixLabel)
    }

    Write-Host "`nEnter the number of the Office key to remove: " -ForegroundColor Cyan -NoNewline
    $selection = ([string](Read-Host)).Trim()
    $index = 0
    if (-not [int]::TryParse($selection, [ref]$index) -or $index -lt 1 -or $index -gt $recordCount) {
        Write-ErrorMessage "Invalid selection. Enter a number between 1 and $recordCount."
        Pause-Screen
        return $false
    }

    $selected = $records[$index - 1]
    $suffix = ([string]$selected.OfficePartialProductKey).Trim().ToUpperInvariant()
    if (-not $suffix) {
        Write-ErrorMessage "This record has no readable product-key suffix; it cannot be removed by suffix."
        Pause-Screen
        return $false
    }
    if ($suffixCounts[$suffix] -gt 1) {
        Write-ErrorMessage "The suffix '$suffix' is shared by $($suffixCounts[$suffix]) Office licences."
        Write-WarningMessage "ospp /unpkey targets only the last five characters, so Windows cannot tell these keys apart."
        Write-SkipMessage "Refusing to remove: the wrong licence could be uninstalled."
        Write-TMLog -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Status "Skipped" -Message "Refused ambiguous suffix $suffix"
        Pause-Screen
        return $false
    }

    $confirmed = Confirm-Action -TaskName "Uninstall Office Key" -ImpactDescription "Remove the Office product key ending in '$suffix' ($($selected.OfficeLicenseName)). Reactivation later needs the full key." -RiskLevel "high"
    if (-not $confirmed) {
        Write-InfoMessage "Cancelled; no key was removed."
        Pause-Screen
        return $false
    }

    try {
        $unpResult = & cscript.exe //nologo $ospp "/unpkey:$suffix" 2>&1
        $unpText = ($unpResult | Out-String).Trim()
        Write-Host $unpText -ForegroundColor White
        if ($unpText -notmatch '<Product key uninstallation successful>') {
            Write-ErrorMessage "ospp did not confirm a successful uninstallation for suffix '$suffix'."
            Write-TMLog -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Status "Failed" -Message "ospp /unpkey:$suffix did not confirm success"
            Pause-Screen
            return $false
        }

        # Trust the licensing store, not the command's own success message.
        if (-not (Test-Path -LiteralPath $ospp)) {
            Write-ErrorMessage "ospp.vbs is no longer available; removal cannot be verified."
            Write-TMLog -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Status "Failed" -Message "ospp.vbs missing during verification"
            Pause-Screen
            return $false
        }
        $after = Get-TMOfficeLicenseRecords -OsppPath $ospp
        $stillPresent = @($after | Where-Object { ([string]$_.OfficePartialProductKey).Trim().ToUpperInvariant() -eq $suffix })
        if ($stillPresent.Count -gt 0) {
            Write-ErrorMessage "Verification failed: an Office key ending in '$suffix' is still installed."
            Write-TMLog -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Status "Failed" -Message "Suffix $suffix still present after /unpkey"
            Pause-Screen
            return $false
        }
        if (@($after).Count -eq 0) {
            # An empty re-read is only proof when the store itself says it holds no keys.
            $probe = ((& cscript.exe //nologo $ospp /dstatus 2>&1) | Out-String)
            if ($probe -notmatch 'No installed product keys') {
                Write-ErrorMessage "Could not re-read Office licence records; removal cannot be verified."
                Write-TMLog -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Status "Failed" -Message "Licence store unreadable during verification"
                Pause-Screen
                return $false
            }
        }
    } catch {
        Handle-TMException -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Exception $_.Exception
        Pause-Screen
        return $false
    }

    Write-Success "Verified: no installed Office key ends in '$suffix'."
    Write-TMLog -TaskId "ACT_OFF_UNPKEY" -TaskName "Uninstall Office Key" -Status "Success" -Message "Removed and verified key suffix $suffix"
    Pause-Screen
    return $true
}

function Verify-WindowsUninstall {
    <#
    .SYNOPSIS
        Returns $true only when no Windows licence record keeps a partial key or an activated state.
    #>
    try {
        $licenses = @(Get-CimInstance -ClassName SoftwareLicensingProduct -Filter "ApplicationID='55c92734-d682-4d71-983e-d6ec3f16059f'" -ErrorAction Stop)
        if ($licenses.Count -eq 0) { return $false }
        foreach ($license in $licenses) {
            if ($null -eq $license) { continue }
            if (-not [string]::IsNullOrWhiteSpace([string]$license.PartialProductKey)) { return $false }
            if ($null -ne $license.LicenseStatus -and [int]$license.LicenseStatus -eq 1) { return $false }
        }
        return $true
    } catch {
        return $false
    }
}

function Invoke-UninstallWindowsKey {
    if (-not (Assert-Admin "uninstall Windows product key")) {
        Pause-Screen
        return $false
    }

    Write-SubHeader "UNINSTALL WINDOWS PRODUCT KEY (slmgr.vbs /upk & /cpky)"
    Write-WarningMessage "This removes the installed Windows key and clears it from the registry (/cpky)."

    $snapshot = $null
    try { $snapshot = Get-TMInventorySnapshot } catch { $snapshot = $null }
    $windows = if ($snapshot) { $snapshot.Windows } else { $null }
    $candidates = if ($snapshot) { @($snapshot.WindowsKeys) } else { @() }

    $edition = 'not available'
    $licenseStatus = 'not available'
    $partialKey = 'none'
    if ($windows) {
        if ($windows.ProductName) { $edition = [string]$windows.ProductName }
        if ($windows.LicenseStatusText) { $licenseStatus = [string]$windows.LicenseStatusText }
        if ($windows.PartialProductKey) { $partialKey = [string]$windows.PartialProductKey }
    } else {
        Write-WarningMessage "Could not read the current Windows licence details."
    }

    Write-Host "`nCurrent Windows licence:" -ForegroundColor Cyan
    Write-Host ("   Edition      : {0}" -f $edition)
    Write-Host ("   Status       : {0}" -f $licenseStatus)
    Write-Host ("   Partial key  : {0}" -f $partialKey)

    Write-Host "`nKey candidates:" -ForegroundColor Cyan
    if ($candidates.Count -eq 0) {
        Write-Host "   (none detected)"
    }
    foreach ($candidate in $candidates) {
        $candidateProduct = if ($candidate.ProductName) { [string]$candidate.ProductName } else { 'unknown product' }
        $candidatePartial = if ($candidate.PartialProductKey) { [string]$candidate.PartialProductKey } else { 'unknown' }
        Write-Host ("   [{0}] {1} | partial: {2} | key: {3}" -f $candidate.KeySource, $candidateProduct, $candidatePartial, (Mask-ProductKey -Key ([string]$candidate.FullKey)))
    }
    Write-InfoMessage "A firmware (OA3) OEM key and a digital entitlement both survive /upk; only the installed key and its registry copy are removed."

    $confirmed = Confirm-Action -TaskName "Uninstall Windows Key" -ImpactDescription "Remove the installed Windows product key (/upk) and clear it from the registry (/cpky). Windows reverts to an unactivated/notification state; a firmware OEM key or digital entitlement is not erased." -RiskLevel "high"
    if (-not $confirmed) {
        Write-InfoMessage "Cancelled; no key was removed."
        Pause-Screen
        return $false
    }

    $slmgr = Join-Path $env:SystemRoot "System32\slmgr.vbs"
    try {
        $upkOutput = (& cscript.exe //nologo $slmgr /upk 2>&1 | Out-String).Trim()
        Write-Host $upkOutput -ForegroundColor White
        $cpkyOutput = (& cscript.exe //nologo $slmgr /cpky 2>&1 | Out-String).Trim()
        Write-Host $cpkyOutput -ForegroundColor White
    } catch {
        Handle-TMException -TaskId "ACT_WIN_UPK" -TaskName "Uninstall Windows Key" -Exception $_.Exception
        Pause-Screen
        return $false
    }

    if (-not (Verify-WindowsUninstall)) {
        Write-ErrorMessage "Verification failed: a Windows partial key or an activated licence is still reported."
        Write-TMLog -TaskId "ACT_WIN_UPK" -TaskName "Uninstall Windows Key" -Status "Failed" -Message "Post-/upk verification found a remaining partial key or activated licence"
        Pause-Screen
        return $false
    }

    Write-Success "Verified: Windows no longer reports an installed partial product key."
    Write-InfoMessage "Firmware OEM keys and digital entitlements survive /upk; only the installed key was removed."
    Write-WarningMessage "Restart Windows to finish clearing the activation state."
    Write-TMLog -TaskId "ACT_WIN_UPK" -TaskName "Uninstall Windows Key" -Status "Success" -Message "Key uninstalled, registry clear requested, verification passed"
    Pause-Screen
    return $true
}

function Show-TMActivationMenu {
    $menuItems = @(
        @{ Label = "Activate Windows with 25-character Product Key (slmgr /ipk /ato)"; Action = { Invoke-WindowsKeyActivation } },
        @{ Label = "Activate Microsoft Office with 25-character Product Key (ospp.vbs /act)"; Action = { Invoke-OfficeKeyActivation } },
        @{ Label = "View Detailed Windows Activation Status (slmgr /dli, /xpr)"; Action = { Show-WindowsActivationDetailedStatus } },
        @{ Label = "View Detailed Office Activation Status (ospp.vbs /dstatus)"; Action = { Show-OfficeActivationDetailedStatus } },
        @{ Label = "Uninstall Obsolete Office Key Fragment (ospp.vbs /unpkey)"; Action = { [void](Invoke-UninstallOfficeKey) } },
        @{ Label = "Uninstall Current Windows Product Key (slmgr /upk, /cpky)"; Action = { [void](Invoke-UninstallWindowsKey) } },
        @{ Label = "Windows & Office License Inventory Tool (Full Keys & Cloud Sync)"; Action = { Invoke-LicenseInventoryCheck } },
        @{ Label = "Open Windows Activation Settings GUI (ms-settings:activation)"; Action = { Start-Process "ms-settings:activation" } }
    )
    Show-TMMenu -Title "WINDOWS & MICROSOFT OFFICE PRODUCT ACTIVATION" -MenuItems $menuItems -ExitLabel "Back"
}

# TM-WinCare - License and IT Inventory Tool
# Displays the licensing inventory built by LicenseModel.ps1 and exports / syncs it.
# The model owns decoding and masking; this file is UI plus the two cloud endpoints.

function Invoke-LicenseInventoryCheck {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8

    # ==================== GOOGLE SHEETS / FORM CONFIGURATION ====================
    $WEB_APP_URL      = "https://script.google.com/macros/s/AKfycbyY0fbv2IehFvC8oLCi9sFIYI_HHXNyF2WEfCBdKDOwkW-5MmjFyBacjqbHXfj4R5YI0w/exec"
    $GOOGLE_FORM_URL  = "https://docs.google.com/forms/d/e/1FAIpQLSfrIXm1b_mpo0A_L0Ns4IUOElJSeAqYcOYtMY6REThZP8phKQ/viewform"
    $PREFILL_TEMPLATE = "https://docs.google.com/forms/d/e/1FAIpQLSfrIXm1b_mpo0A_L0Ns4IUOElJSeAqYcOYtMY6REThZP8phKQ/viewform?usp=pp_url&entry.149006453=__TEN_MAY__&entry.2097722978=__UUID__&entry.172201661=__MODEL__&entry.218557984=__SERIAL__&entry.2007771510=__WIN_VER__&entry.901102999=Da+kich+hoat&entry.1856982139=__WIN_KEY__&entry.610740607=__OFF_VER__&entry.695594658=Da+kich+hoat&entry.1357205106=__OFF_KEY__&entry.1710584041=__GHI_CHU__"
    $GOOGLE_SHEET_URL = "https://docs.google.com/spreadsheets/d/1GsDhi-PbcJylNoSbZaXqtzF92ZCOe12LkASalCUdHQQ/edit"
    # ============================================================================

    function Format-ValueLocal($Value) {
        if ($null -eq $Value -or [string]::IsNullOrWhiteSpace([string]$Value)) { return 'not available' }
        return [string]$Value
    }

    # Masking is the model's rule, never a second implementation here.
    function Format-KeyLocal {
        param ([string]$Key, [bool]$ShowFull)
        if ([string]::IsNullOrWhiteSpace($Key)) { return 'not available' }
        if ($ShowFull) { return $Key.Trim() }
        return (Mask-ProductKey -Key $Key)
    }

    function Format-OfficeStatusLocal {
        $records = @($snap.OfficeLicenses)
        if ($records.Count -eq 0) { return 'not available' }
        foreach ($record in $records) {
            if ($record.OfficeLicenseStatus -eq '---LICENSED---') { return 'Activated' }
        }
        return 'Unactivated'
    }

    # Full keys print only after a Y answer and an explicit re-typed confirmation.
    function Read-FullKeyConsentLocal {
        param ([string]$Prompt = "Show full product keys? (Y/N)")
        $answer = [string](Read-Host $Prompt)
        if ($answer.Trim().ToUpperInvariant() -ne 'Y') { return $false }
        $confirm = [string](Read-Host "Type FULL to confirm showing full product keys")
        return ($confirm.Trim().ToUpperInvariant() -eq 'FULL')
    }

    function Show-TerminalInfoLocal {
        $showFull = Read-FullKeyConsentLocal
        $win = $snap.Windows

        Write-Host "`n================ SYSTEM INVENTORY & LICENSE OVERVIEW ================" -ForegroundColor Green
        Write-Host ("  Scanned At         : {0}" -f (Format-ValueLocal $snap.ScannedAt))
        Write-Host ("  Scan ID            : {0}" -f (Format-ValueLocal $snap.ScanId))
        Write-Host ("  Device ID          : {0} (source: {1})" -f (Format-ValueLocal $snap.DeviceIdentity.DeviceId), (Format-ValueLocal $snap.DeviceIdentity.Source))
        Write-Host ("  Computer Name      : {0}" -f (Format-ValueLocal $snap.Hardware.ComputerName)) -ForegroundColor Yellow
        Write-Host ("  Domain             : {0}" -f (Format-ValueLocal $snap.Hardware.Domain))
        Write-Host ("  Manufacturer       : {0}" -f (Format-ValueLocal $snap.Hardware.Manufacturer))
        Write-Host ("  Model              : {0}" -f (Format-ValueLocal $snap.Hardware.Model))
        Write-Host ("  System UUID        : {0}" -f (Format-ValueLocal $snap.Hardware.SystemUuid))
        Write-Host ("  Baseboard          : {0}" -f (Format-ValueLocal ("{0} {1}" -f $snap.Hardware.BaseboardManufacturer, $snap.Hardware.BaseboardModel).Trim()))
        Write-Host ("  Baseboard Serial   : {0}" -f (Format-ValueLocal $snap.Hardware.BaseboardSerial))
        Write-Host ("  Operating System   : {0}" -f (Format-ValueLocal $snap.Os.Caption))
        Write-Host ("  Version / Build    : {0} / {1} ({2})" -f (Format-ValueLocal $snap.Os.Version), (Format-ValueLocal $snap.Os.Build), (Format-ValueLocal $snap.Os.Architecture))
        Write-Host ("  Windows Product    : {0}" -f (Format-ValueLocal $win.ProductName))
        # Only the SoftwareLicensingProduct record may label Windows as active.
        if ($win.LicenseStatusText -eq 'Activated') {
            Write-Host ("  Windows Status     : Activated (license code {0})" -f $win.LicenseStatus) -ForegroundColor Green
        } elseif ($win.LicenseStatusText -eq 'Unactivated') {
            Write-Host ("  Windows Status     : Unactivated (license code {0})" -f $win.LicenseStatus) -ForegroundColor Yellow
        } else {
            Write-Host "  Windows Status     : not available (no SoftwareLicensingProduct record)" -ForegroundColor DarkGray
        }
        Write-Host ("  License Channel    : {0}" -f (Format-ValueLocal $win.LicenseChannel))
        Write-Host ("  Partial Key        : {0}" -f (Format-ValueLocal $win.PartialProductKey))

        Write-Host "  Windows Key Candidates:" -ForegroundColor Cyan
        $candidates = @($snap.WindowsKeys)
        if ($candidates.Count -eq 0) {
            Write-Host "    (none detected)"
        }
        foreach ($candidate in $candidates) {
            Write-Host ("    [{0}] key: {1} | current: {2} | confidence: {3}" -f (Format-ValueLocal $candidate.KeySource), (Format-KeyLocal $candidate.FullKey $showFull), $candidate.IsCurrentInstalledKey, (Format-ValueLocal $candidate.MatchConfidence))
        }

        Write-Host "  Office Licenses:" -ForegroundColor Cyan
        $officeRecords = @($snap.OfficeLicenses)
        if ($officeRecords.Count -eq 0) {
            Write-Host "    not available (no ospp.vbs records found)"
        }
        $index = 0
        foreach ($record in $officeRecords) {
            $index++
            $officeKey = if ($record.FullKeyCandidate) { $record.FullKeyCandidate } else { $record.OfficePartialProductKey }
            Write-Host ("    {0}. {1} | status: {2} | SKU: {3} | partial: {4} | key: {5}" -f $index, (Format-ValueLocal $record.OfficeProductName), (Format-ValueLocal $record.OfficeLicenseStatus), (Format-ValueLocal $record.OfficeSkuId), (Format-ValueLocal $record.OfficePartialProductKey), (Format-KeyLocal $officeKey $showFull))
        }
        Write-Host "=====================================================================" -ForegroundColor Green
        Pause-Screen
    }

    function Show-WindowsLicenseRecordsLocal {
        $showFull = Read-FullKeyConsentLocal
        $win = $snap.Windows

        Write-Host "`n================ WINDOWS LICENSE RECORDS ================" -ForegroundColor Green
        Write-Host ("  Product Name      : {0}" -f (Format-ValueLocal $win.ProductName))
        Write-Host ("  License Name      : {0}" -f (Format-ValueLocal $win.LicenseName))
        Write-Host ("  Description       : {0}" -f (Format-ValueLocal $win.LicenseDescription))
        # No SoftwareLicensingProduct record means there is no recorded code to quote.
        if ($win.LicenseStatusText -and $win.LicenseStatusText -ne 'Unknown') {
            Write-Host ("  Status            : {0} (license code {1})" -f $win.LicenseStatusText, $win.LicenseStatus)
        } else {
            Write-Host ("  Status            : {0}" -f (Format-ValueLocal $win.LicenseStatusText))
        }
        Write-Host ("  Channel           : {0}" -f (Format-ValueLocal $win.LicenseChannel))
        Write-Host ("  Partial Key       : {0}" -f (Format-ValueLocal $win.PartialProductKey))

        Write-Host "`n  Key Candidates:" -ForegroundColor Cyan
        $candidates = @($snap.WindowsKeys)
        if ($candidates.Count -eq 0) {
            Write-Host "    not available (no Windows product-key source returned a value)"
        }
        $index = 0
        foreach ($candidate in $candidates) {
            $index++
            $statusText = if ($null -eq $candidate.LicenseStatus -or $candidate.LicenseStatus -eq '') { 'not available' } elseif ([int]$candidate.LicenseStatus -eq 1) { 'Activated' } else { "Not activated (code $($candidate.LicenseStatus))" }
            Write-Host ("  {0}. Source        : {1}" -f $index, (Format-ValueLocal $candidate.KeySource))
            Write-Host ("     Product        : {0}" -f (Format-ValueLocal $candidate.ProductName))
            Write-Host ("     Description    : {0}" -f (Format-ValueLocal $candidate.Description))
            Write-Host ("     License Status : {0}" -f $statusText)
            Write-Host ("     Partial Key    : {0}" -f (Format-ValueLocal $candidate.PartialProductKey))
            Write-Host ("     Product Key    : {0}" -f (Format-KeyLocal $candidate.FullKey $showFull)) -ForegroundColor Cyan
            Write-Host ("     Current Key    : {0} | Confidence: {1}" -f $candidate.IsCurrentInstalledKey, (Format-ValueLocal $candidate.MatchConfidence))
            Write-Host ("     Note           : {0}" -f (Format-ValueLocal $candidate.DetectionNotes)) -ForegroundColor DarkGray
        }
        Write-Host "=========================================================" -ForegroundColor Green
        Pause-Screen
    }

    function Show-OfficeLicenseRecordsLocal {
        $showFull = Read-FullKeyConsentLocal
        $records = @($snap.OfficeLicenses)

        Write-Host "`n================ OFFICE LICENSE RECORDS =================" -ForegroundColor Green
        if ($records.Count -eq 0) {
            Write-Host "  not available (ospp.vbs not found or returned no licenses)"
            Write-Host "=========================================================" -ForegroundColor Green
            Pause-Screen
            return
        }
        $index = 0
        foreach ($record in $records) {
            $index++
            $officeKey = if ($record.FullKeyCandidate) { $record.FullKeyCandidate } else { $record.OfficePartialProductKey }
            Write-Host ("  {0}. {1}" -f $index, (Format-ValueLocal $record.OfficeLicenseName)) -ForegroundColor Cyan
            Write-Host ("     Product        : {0}" -f (Format-ValueLocal $record.OfficeProductName))
            Write-Host ("     Description    : {0}" -f (Format-ValueLocal $record.OfficeLicenseDescription))
            Write-Host ("     Status         : {0}" -f (Format-ValueLocal $record.OfficeLicenseStatus))
            Write-Host ("     Error Code     : {0}" -f (Format-ValueLocal $record.OfficeErrorCode))
            Write-Host ("     Partial Key    : {0}" -f (Format-ValueLocal $record.OfficePartialProductKey))
            $keyLabel = Format-KeyLocal $officeKey $showFull
            if (-not $record.FullKeyCandidate -and $record.OfficePartialProductKey) { $keyLabel = "$keyLabel (partial only)" }
            Write-Host ("     Product Key    : {0} (match: {1})" -f $keyLabel, (Format-ValueLocal $record.FullKeyMatchStatus)) -ForegroundColor Cyan
            Write-Host ("     SKU ID         : {0}" -f (Format-ValueLocal $record.OfficeSkuId))
            Write-Host ("     Version        : {0} ({1})" -f (Format-ValueLocal $record.OfficeVersion), (Format-ValueLocal $record.OfficeInstallType))
            Write-Host ("     OSPP           : {0}" -f (Format-ValueLocal $record.OsppPath))
        }
        Write-Host "=========================================================" -ForegroundColor Green
        Pause-Screen
    }

    function Export-InventoryLocal {
        Write-Host "`nSelect export format:" -ForegroundColor Cyan
        Write-Host "  CSV  - one row per license record (spreadsheet friendly)"
        Write-Host "  JSON - full inventory tree"
        Write-Host "  TXT  - human readable report"
        $formatInput = [string](Read-Host "Format (CSV/JSON/TXT) [TXT]")
        $format = if ([string]::IsNullOrWhiteSpace($formatInput)) { 'TXT' } else { $formatInput.Trim().ToUpperInvariant() }
        if (@('CSV', 'JSON', 'TXT') -notcontains $format) {
            Write-Host "[!] Invalid format '$formatInput'. Choose CSV, JSON or TXT." -ForegroundColor Red
            Pause-Screen
            return
        }

        $includeFullKeys = Read-FullKeyConsentLocal -Prompt "Include full product keys? (Y/N)"

        $folder = [System.Environment]::GetFolderPath('Desktop')
        if ([string]::IsNullOrWhiteSpace($folder)) { $folder = $env:TEMP }
        $deviceName = $snap.Hardware.ComputerName -replace '[^\w.-]', '_'
        if ([string]::IsNullOrWhiteSpace($deviceName)) { $deviceName = 'DEVICE' }
        $path = Join-Path $folder ("TM-WinCare_Inventory_{0}_{1}.{2}" -f $deviceName, (Get-Date -Format 'yyyyMMdd_HHmmss'), $format.ToLowerInvariant())

        try {
            $written = Export-TMInventorySnapshot -Snapshot $snap -Format $format -Path $path -IncludeFullKeys:$includeFullKeys
            $keyNote = if ($includeFullKeys) { 'full keys included' } else { 'keys masked' }
            Write-Host "[+] Exported $format inventory ($keyNote): $written" -ForegroundColor Green
        } catch {
            Write-Host "[!] EXPORT FAILED: $($_.Exception.Message)" -ForegroundColor Red
        }
        Pause-Screen
    }

    function Send-ToGoogleSheetsLocal {
        $secure = Read-Host "Enter secret security PIN to authorize sync" -AsSecureString
        $pin = if ($null -eq $secure) { '' } else { [System.Net.NetworkCredential]::new('', $secure).Password }
        if ([string]::IsNullOrWhiteSpace($pin)) {
            Write-Host "[!] Sync cancelled: an empty PIN is not allowed." -ForegroundColor Red
            Pause-Screen
            return
        }

        $requestId = [guid]::NewGuid().ToString()
        $response = $null
        $failure = $null

        Write-Host "[*] Syncing inventory data to Google Sheets..." -ForegroundColor Yellow
        $env:TM_WINCARE_PIN = $pin
        try {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            # Masked keys by default: full keys are never uploaded without consent.
            $payload = New-TMSyncPayload -Snapshot $snap -RequestId $requestId
            $json = $payload | ConvertTo-Json -Depth 12 -Compress
            $response = Invoke-RestMethod -Uri $WEB_APP_URL -Method Post -Body ([System.Text.Encoding]::UTF8.GetBytes($json)) -ContentType "text/plain; charset=utf-8"
        } catch {
            $failure = $_.Exception.Message
        } finally {
            Remove-Item Env:\TM_WINCARE_PIN -ErrorAction SilentlyContinue
        }

        if ($failure) {
            Write-Host "[!] SYNC ERROR: $failure" -ForegroundColor Red
            Pause-Screen
            return
        }
        if ($null -eq $response) {
            Write-Host "[!] Sync failed: the server returned an empty response." -ForegroundColor Red
            Pause-Screen
            return
        }
        if ([string]$response.requestId -ne $requestId) {
            Write-Host "[!] Sync failed: response requestId '$($response.requestId)' does not match the request sent." -ForegroundColor Red
            Pause-Screen
            return
        }

        $status = [string]$response.status
        if ($status -ne 'inserted' -and $status -ne 'updated') {
            $detail = if ($response.message) { [string]$response.message } else { "server status '$status'" }
            Write-Host "[!] Sync failed: $detail." -ForegroundColor Red
            Pause-Screen
            return
        }

        $action = if ($status -eq 'inserted') { 'Added a new device entry' } else { 'Updated the existing device entry' }
        Write-Host "[+] SUCCESS! $action ($(Format-ValueLocal $response.deviceAction)) for $($snap.Hardware.ComputerName)." -ForegroundColor Green
        Write-Host ("    History row: {0} | License rows written: {1} | Schema: v{2}" -f (Format-ValueLocal $response.historyRow), (Format-ValueLocal $response.licenseRowsWritten), (Format-ValueLocal $response.schemaVersion))
        Pause-Screen
    }

    function Open-GoogleFormLocal {
        Write-Host "`nSelect Google Form mode:" -ForegroundColor Cyan
        Write-Host "  [1] Open Google Form and copy device info to Clipboard"
        Write-Host "  [2] Open blank Google Form"
        $fChoice = Read-Host "Choice (1/2)"

        $winKey = ''
        foreach ($candidate in @($snap.WindowsKeys)) {
            if ($candidate.IsCurrentInstalledKey) { $winKey = $candidate.FullKey; break }
        }
        if ([string]::IsNullOrWhiteSpace($winKey) -and $snap.Windows.PartialProductKey) {
            $winKey = "XXXXX-$($snap.Windows.PartialProductKey)"
        }
        # The form is a URL that lives in browser history: masked unless empty.
        if ($winKey) { $winKey = Mask-ProductKey -Key $winKey }

        $officeNames = @($snap.OfficeLicenses | ForEach-Object { $_.OfficeProductName } | Where-Object { $_ } | Select-Object -Unique)
        $officeKeyLines = @()
        foreach ($record in @($snap.OfficeLicenses)) {
            if ($record.OfficePartialProductKey) {
                $officeKeyLines += (Mask-ProductKey -Key $record.OfficePartialProductKey)
            }
        }

        if ($fChoice -eq "1" -and $PREFILL_TEMPLATE -ne "") {
            $note = [string](Read-Host "Enter additional notes for Form (Press Enter to skip)")
            $url = $PREFILL_TEMPLATE
            $url = $url.Replace("__TEN_MAY__", [uri]::EscapeDataString($snap.Hardware.ComputerName))
            $url = $url.Replace("__UUID__", [uri]::EscapeDataString($snap.Hardware.SystemUuid))
            $url = $url.Replace("__MODEL__", [uri]::EscapeDataString(("{0} {1}" -f $snap.Hardware.Manufacturer, $snap.Hardware.Model).Trim()))
            $url = $url.Replace("__SERIAL__", [uri]::EscapeDataString($snap.Hardware.BaseboardSerial))
            $url = $url.Replace("__WIN_VER__", [uri]::EscapeDataString($snap.Os.Caption))
            $url = $url.Replace("__WIN_KEY__", [uri]::EscapeDataString($winKey))
            $url = $url.Replace("__OFF_VER__", [uri]::EscapeDataString($(if ($officeNames.Count -gt 0) { $officeNames -join ' | ' } else { 'Not Installed' })))
            $url = $url.Replace("__OFF_KEY__", [uri]::EscapeDataString($(if ($officeKeyLines.Count -gt 0) { $officeKeyLines -join ' | ' } else { 'N/A' })))
            $url = $url.Replace("__GHI_CHU__", [uri]::EscapeDataString($note))

            $regex = [regex]"Da\+kich\+hoat|Da%20kich%20hoat"
            $url = $regex.Replace($url, [uri]::EscapeDataString($snap.Windows.LicenseStatusText), 1)
            $url = $regex.Replace($url, [uri]::EscapeDataString((Format-OfficeStatusLocal)), 1)

            Write-Host "[*] Opening Google Form (prefilled with device specs, keys masked)..." -ForegroundColor Green
            Start-Process $url
        } else {
            $clipText = "Computer: $($snap.Hardware.ComputerName) | UUID: $($snap.Hardware.SystemUuid) | Main: $($snap.Hardware.Manufacturer) $($snap.Hardware.Model) | Serial: $($snap.Hardware.BaseboardSerial) | Win: $($snap.Os.Caption) ($($snap.Windows.LicenseStatusText)) | Office: $(if ($officeNames.Count -gt 0) { $officeNames -join ' | ' } else { 'Not Installed' })"
            Set-Clipboard -Value $clipText
            Write-Host "[+] Copied device information summary to Clipboard!" -ForegroundColor Cyan
            Start-Process $GOOGLE_FORM_URL
        }
    }

    Write-Host "`n[*] Scanning hardware, Windows and Office licensing..." -ForegroundColor Cyan
    $snap = Get-TMInventorySnapshot
    Show-TerminalInfoLocal

    while ($true) {
        Write-Host "`n=============== LICENSE & IT INVENTORY MENU ===============" -ForegroundColor Cyan
        Write-Host "[1] Scan Windows, Office & Hardware Inventory"
        Write-Host "[2] View Detailed Windows License Records"
        Write-Host "[3] View All Office License Records"
        Write-Host "[4] Activate / Change Windows Product Key" -ForegroundColor Green
        Write-Host "[5] Activate / Change Office Product Key" -ForegroundColor Green
        Write-Host "[6] Remove Installed Windows Product Key"
        Write-Host "[7] Remove Selected Office Product Key"
        Write-Host "[8] Export Inventory (CSV / JSON / TXT)"
        Write-Host "[9] Sync Inventory to Google Sheets"
        Write-Host "[10] Open Google Sheets"
        Write-Host "[11] Open Google Form (legacy)"
        Write-Host "[0] Exit"
        Write-Host "===========================================================" -ForegroundColor Cyan
        $choice = Read-Host "Enter your choice (0-11)"

        switch ($choice) {
            "1" {
                Write-Host "`n[*] Rescanning hardware, Windows and Office licensing..." -ForegroundColor Cyan
                $snap = Get-TMInventorySnapshot
                Show-TerminalInfoLocal
            }
            "2" { Show-WindowsLicenseRecordsLocal }
            "3" { Show-OfficeLicenseRecordsLocal }
            "4" { Invoke-WindowsKeyActivation; Write-Host "[*] Run [1] to refresh the inventory after activation." -ForegroundColor DarkGray }
            "5" { Invoke-OfficeKeyActivation; Write-Host "[*] Run [1] to refresh the inventory after activation." -ForegroundColor DarkGray }
            "6" { [void](Invoke-UninstallWindowsKey); Write-Host "[*] Run [1] to refresh the inventory after removal." -ForegroundColor DarkGray }
            "7" { [void](Invoke-UninstallOfficeKey); Write-Host "[*] Run [1] to refresh the inventory after removal." -ForegroundColor DarkGray }
            "8" { Export-InventoryLocal }
            "9" { Send-ToGoogleSheetsLocal }
            "10" {
                Write-Host "[*] Opening Google Sheets..." -ForegroundColor Green
                Start-Process $GOOGLE_SHEET_URL
            }
            "11" { Open-GoogleFormLocal }
            "0" { return }
            default { Write-Host "[!] Please select between 0 and 11." -ForegroundColor Yellow }
        }
    }
}

Invoke-LicenseInventoryCheck
