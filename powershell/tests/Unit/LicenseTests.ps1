# TM-WinCare - Unit Tests for Licensing Modules
# Adheres to Section 15 of TM-WinCare-Architecture-v1.2.md

$testRoot = $PSScriptRoot
$srcRoot = Join-Path $testRoot "../../src"

Write-Host "=========================================================" -ForegroundColor Cyan
Write-Host "             TM-WINCARE - LICENSE TEST SUITE            " -ForegroundColor White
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

. (Join-Path $srcRoot "Modules/Licensing/LicenseModel.ps1")

Assert-Test -Name "All-zero DigitalProductId decodes to 25 B characters" -TestBlock {
    $bin = New-Object byte[] 164
    $key = ConvertFrom-DigitalProductId -DigitalProductId $bin
    return ($key -eq "BBBBB-BBBBB-BBBBB-BBBBB-BBBBB" -and $bin[52] -eq 0)
}

Assert-Test -Name "Short or null DigitalProductId returns null" -TestBlock {
    return ($null -eq (ConvertFrom-DigitalProductId -DigitalProductId ([byte[]](1,2,3))) -and
            $null -eq (ConvertFrom-DigitalProductId -DigitalProductId $null))
}

Assert-Test -Name "Mask keeps only the last five characters" -TestBlock {
    return ((Mask-ProductKey -Key "BBBBB-CCCCC-DDDDD-FFFFF-GGGGG") -eq "*****-*****-*****-*****-GGGGG")
}

Assert-Test -Name "Placeholder identifiers are rejected" -TestBlock {
    return (Test-PlaceholderIdentifier "N/A") -and
           (Test-PlaceholderIdentifier "00000000-0000-0000-0000-000000000000") -and
           (Test-PlaceholderIdentifier "Default string") -and
           (-not (Test-PlaceholderIdentifier "4C4C4544-0038-3010-8052-B4C04F4D3332"))
}

Assert-Test -Name "Valid UUID becomes a normalized UUID device ID" -TestBlock {
    $id = Get-TMDeviceIdentity -SystemUuid "4C4C4544-0038-3010-8052-B4C04F4D3332" -BaseboardSerial "SER" -Manufacturer "Dell" -Model "OptiPlex"
    return ($id.DeviceId -eq "UUID:4c4c4544-0038-3010-8052-b4c04f4d3332" -and $id.Source -eq "UUID")
}

Assert-Test -Name "Missing hardware produces one stable local GUID" -TestBlock {
    $state = Join-Path ([System.IO.Path]::GetTempPath()) ("tm-device-" + [guid]::NewGuid() + ".json")
    $a = Get-TMDeviceIdentity -SystemUuid "N/A" -BaseboardSerial "N/A" -Manufacturer "N/A" -Model "N/A" -StatePath $state
    $b = Get-TMDeviceIdentity -SystemUuid "N/A" -BaseboardSerial "N/A" -Manufacturer "N/A" -Model "N/A" -StatePath $state
    $ok = ($a.DeviceId -eq $b.DeviceId) -and $a.DeviceId.StartsWith("LOCAL:") -and (Test-Path $state)
    Remove-Item $state -Force -ErrorAction SilentlyContinue
    return $ok
}

Assert-Test -Name "Hardware fingerprint is deterministic when only serial exists" -TestBlock {
    $a = Get-TMDeviceIdentity -SystemUuid "" -BaseboardSerial "ABC123" -Manufacturer "Dell" -Model "X"
    $b = Get-TMDeviceIdentity -SystemUuid "" -BaseboardSerial "abc123 " -Manufacturer "Dell" -Model "x"
    return ($a.DeviceId -eq $b.DeviceId -and $a.DeviceId.StartsWith("HW:") -and $a.DeviceId.Length -eq 67)
}

Assert-Test -Name "Braced all-zero GUID falls through to hardware fingerprint" -TestBlock {
    $id = Get-TMDeviceIdentity -SystemUuid "{00000000-0000-0000-0000-000000000000}" -BaseboardSerial "ABC123" -Manufacturer "Dell" -Model "X"
    return ($id.Source -eq "Hardware" -and $id.DeviceId.StartsWith("HW:"))
}

$osppFixture = Get-Content (Join-Path $PSScriptRoot "../Fixtures/ospp-dstatusall.txt") -Raw

Assert-Test -Name "Ospp text parses into one record per license block" -TestBlock {
    $recs = @(ConvertFrom-OsppStatus -Text $osppFixture)
    return ($recs.Count -eq 2 -and
            $recs[0].OfficeSkuId -eq "11111111-2222-3333-4444-555555555555" -and
            $recs[1].OfficeLicenseStatus -match "OOB_GRACE" -and
            $recs[1].OfficePartialProductKey -eq "ABCDE")
}

Assert-Test -Name "One suffix match is Exact" -TestBlock {
    $m = Resolve-OfficeKeyMatch -PartialKey "ABCDE" -Candidates @("BBBBB-CCCCC-DDDDD-FFFFF-ABCDE")
    return ($m.Status -eq "Exact" -and $m.FullKey -eq "BBBBB-CCCCC-DDDDD-FFFFF-ABCDE")
}

Assert-Test -Name "Two suffix matches are Ambiguous and return both" -TestBlock {
    $m = Resolve-OfficeKeyMatch -PartialKey "ABCDE" -Candidates @(
        "BBBBB-CCCCC-DDDDD-FFFFF-ABCDE",
        "GGGGG-HHHHH-JJJJJ-KKKKK-ABCDE")
    return ($m.Status -eq "Ambiguous" -and $m.Matches.Count -eq 2 -and $null -eq $m.FullKey)
}

Assert-Test -Name "No match and unavailable source are distinct" -TestBlock {
    $none = Resolve-OfficeKeyMatch -PartialKey "ABCDE" -Candidates @("BBBBB-CCCCC-DDDDD-FFFFF-ZZZZZ")
    $unavailable = Resolve-OfficeKeyMatch -PartialKey "ABCDE" -Candidates $null
    return ($none.Status -eq "NoCandidate" -and $unavailable.Status -eq "Unavailable")
}

Assert-Test -Name "Fixture records with a shared suffix never auto-pick a full key" -TestBlock {
    $recs = @(ConvertFrom-OsppStatus -Text $osppFixture)
    $candidates = @(
        "BBBBB-CCCCC-DDDDD-FFFFF-$($recs[0].OfficePartialProductKey)",
        "GGGGG-HHHHH-JJJJJ-KKKKK-$($recs[1].OfficePartialProductKey)")
    $resolved = @($recs | ForEach-Object { Resolve-OfficeKeyMatch -PartialKey $_.OfficePartialProductKey -Candidates $candidates })
    return ($resolved.Count -eq 2 -and
            @($resolved | Where-Object { $_.Status -eq "Ambiguous" }).Count -eq 2 -and
            @($resolved | Where-Object { $null -eq $_.FullKey }).Count -eq 2)
}

$dummy = Get-Content (Join-Path $PSScriptRoot "../Fixtures/dummy-inventory.json") -Raw | ConvertFrom-Json

Assert-Test -Name "Windows candidates keep separate provenance and no false Active label" -TestBlock {
    $lic = @([pscustomobject]@{ ProductName = "Windows 11 Pro"; Description = "Retail"; LicenseStatus = 1; PartialProductKey = "GGGGG" })
    $c = @(New-TMWindowsKeyCandidates -InstalledKey "BBBBB-CCCCC-DDDDD-FFFFF-GGGGG" -BackupKey "HHHHH-JJJJJ-KKKKK-MMMMM-NNNNN" -OemKey "PPPPP-QQQQQ-RRRRR-TTTTT-VVVVV" -Licenses $lic)
    return ($c.Count -eq 3 -and
            ($c | Where-Object KeySource -eq "InstalledRegistry").IsCurrentInstalledKey -eq $true -and
            ($c | Where-Object KeySource -eq "BackupProductKeyDefault").IsCurrentInstalledKey -eq $false -and
            ($c | Where-Object KeySource -eq "FirmwareOA3").IsCurrentInstalledKey -eq $false)
}

Assert-Test -Name "Sync payload is schema v2 and omits full keys by default" -TestBlock {
    $snap = $dummy | ConvertTo-Json -Depth 8 | ConvertFrom-Json
    $before = $snap.WindowsKeys[0].FullKey
    $p = New-TMSyncPayload -Snapshot $snap -RequestId "req-1"
    $json = $p | ConvertTo-Json -Depth 8 -Compress
    return ($p.schemaVersion -eq 2 -and
            $p.requestId -eq "req-1" -and
            $p.options.includeFullKeys -eq $false -and
            $p.device.deviceId -eq $snap.DeviceIdentity.DeviceId -and
            $json -notmatch "BBBBB-CCCCC" -and
            $snap.WindowsKeys[0].FullKey -eq $before -and
            $p.inventory.officeLicenses[0].FullKeyCandidate -eq (Mask-ProductKey -Key "BBBBB-CCCCC-DDDDD-FFFFF-GGGGG"))
}

Assert-Test -Name "Unactivated licence rows never mark a candidate as current" -TestBlock {
    $lic = @([pscustomobject]@{ ProductName = "Windows 11 Pro"; Description = "Retail"; LicenseStatus = 0; PartialProductKey = "GGGGG" })
    $c = @(New-TMWindowsKeyCandidates -InstalledKey "BBBBB-CCCCC-DDDDD-FFFFF-GGGGG" -Licenses $lic)
    return ($c.Count -eq 1 -and $c[0].IsCurrentInstalledKey -eq $false)
}

Assert-Test -Name "Empty snapshot CSV still writes the header row" -TestBlock {
    $snap = [pscustomobject]@{
        ScanId         = "s"
        ScannedAt      = "t"
        DeviceIdentity = [pscustomobject]@{ DeviceId = "d" }
        Hardware       = [pscustomobject]@{ ComputerName = "c" }
        Windows        = [pscustomobject]@{ Keys = @() }
        OfficeLicenses = @()
    }
    $path = Join-Path ([System.IO.Path]::GetTempPath()) ("tm-export-" + [guid]::NewGuid() + ".csv")
    Export-TMInventorySnapshot -Snapshot $snap -Format CSV -Path $path | Out-Null
    $header = Get-Content $path -TotalCount 1
    Remove-Item $path -Force -ErrorAction SilentlyContinue
    return ($header -match "RecordType" -and $header -match "DetectionNotes")
}

Assert-Test -Name "Default export never contains a full key" -TestBlock {
    $snap = $dummy | ConvertTo-Json -Depth 8 | ConvertFrom-Json
    $path = Join-Path ([System.IO.Path]::GetTempPath()) ("tm-export-" + [guid]::NewGuid() + ".json")
    Export-TMInventorySnapshot -Snapshot $snap -Format JSON -Path $path | Out-Null
    $text = Get-Content $path -Raw
    Remove-Item $path -Force -ErrorAction SilentlyContinue
    $exported = $text | ConvertFrom-Json
    return ($text -notmatch "BBBBB-CCCCC" -and
            $exported.OfficeLicenses[0].FullKeyCandidate -eq (Mask-ProductKey -Key "BBBBB-CCCCC-DDDDD-FFFFF-GGGGG"))
}

Assert-Test -Name "Opt-in export contains the full key" -TestBlock {
    $snap = $dummy | ConvertTo-Json -Depth 8 | ConvertFrom-Json
    $path = Join-Path ([System.IO.Path]::GetTempPath()) ("tm-export-" + [guid]::NewGuid() + ".json")
    Export-TMInventorySnapshot -Snapshot $snap -Format JSON -Path $path -IncludeFullKeys | Out-Null
    $text = Get-Content $path -Raw
    Remove-Item $path -Force -ErrorAction SilentlyContinue
    return ($text -match "BBBBB-CCCCC")
}

Write-Host "=========================================================" -ForegroundColor Cyan
Write-Host " Results: $passed passed, $failed failed." -ForegroundColor $(if ($failed -eq 0) { "Green" } else { "Red" })
Write-Host "=========================================================" -ForegroundColor Cyan
if ($failed -gt 0) { exit 1 }
