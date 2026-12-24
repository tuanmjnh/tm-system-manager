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
