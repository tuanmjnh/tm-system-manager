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
