# Google Apps Script endpoint (schema v2)

`Windows&OfficeLicenseManagement` is the web app that receives the licence
inventory from TM-WinCare client v1.3.0+ (`schemaVersion: 2`). It writes to
four tabs: `Devices`, `ScanHistory`, `Licenses`, `SyncEvents`. The legacy
`Danh_Sach_May` tab is read-only from this script's point of view and must not
be renamed, reordered, or written to.

## Deploy

1. Open the spreadsheet, then **Extensions > Apps Script**.
2. Paste `Windows&OfficeLicenseManagement` into `Code.gs` (replace the old
   version using the legacy `Danh_Sach_May` column layout).
3. **Project Settings > Script properties**, add `TM_PIN` with the shared
   operator PIN. The endpoint fails closed while `TM_PIN` is missing. Do not
   commit the PIN to the repository.
4. **Open the kill switch.** The endpoint only accepts data while the switch is
   on. It reads cell `A1` of the `Summary` tab first (legacy `Thong_Ke` is also
   supported as fallback): `ON` or `MO` opens it and any other value closes it.
   If that cell is blank, or the tab does not exist, it reads the script
   property `TM_KILL_SWITCH` (`ON`/`MO` opens it). If neither is set, the
   endpoint stays **closed** (fail-closed default). Create the `Summary` tab
   with `A1 = ON` (or set `TM_KILL_SWITCH = ON`) before the first scan, and set
   it to `OFF` to stop all writes in a hurry.
5. In the editor run `setupSchemaV2` once. It creates/repairs the four tabs with
   the canonical header rows and is safe to re-run (headers are rewritten in
   place, never appended).
6. **Deploy > New deployment > Web app**, execute as *Me*, access *Anyone* (the
   client posts from Windows PowerShell without a Google session), then copy
   the `/exec` URL into the client configuration.
7. **Restrict the spreadsheet's sharing.** Share it only with the technicians
   who run the inventory, and remove any "Anyone with the link" access: the
   legacy `Danh_Sach_May` tab still holds full product keys.
8. Rotate any PIN that was ever embedded in a public script, log, or chat: the
   static PIN is a shared secret, not strong authentication.

Keep `Danh_Sach_May` as a read-only rollback copy. `setupFormAndTrigger` and
`getFormConfigForBat` remain for Google Form operators; form responses now land
in `ScanHistory` as `Device_ID = UNRESOLVED:FORM`, `Sync_Status = unresolved`,
and never touch `Devices`.

## Fast CLI deploy with `clasp` (public repo safe)

Updating an existing deployment keeps the same `/exec` URL, so you do **not**
need to change `$global:TM_WEB_APP_URL` in the PowerShell scripts or the URL
configured in TM System Manager. Only creating a *new* deployment generates a
new URL.

This folder includes:
- `.claspignore` — pushes only `Windows&OfficeLicenseManagement.js` (and
  `appsscript.json` if present); ignores `selftest.js`, `README.md`, and local
  config files.
- `.clasp.json.example` — template with a placeholder `scriptId`.
- `.clasp.json` is gitignored so your real `scriptId` is never committed to a
  public repository.

### One-time setup

1. Install `clasp` and sign in:
   ```powershell
   npm install -g @google/clasp
   clasp login
   ```
2. Enable **Google Apps Script API** at
   `https://script.google.com/home/usersettings`.
3. Copy the template inside `apps-script/` and fill in your real `scriptId`:
   ```powershell
   Copy-Item apps-script\.clasp.json.example apps-script\.clasp.json
   ```
4. List existing deployments once to grab your `<DEPLOYMENT_ID>`:
   ```powershell
   cd apps-script
   clasp deployments
   ```

### Update & deploy in one command

1. Copy the deployment template once and fill in your versioned `<DEPLOYMENT_ID>`
   (do **not** use `@HEAD` — `@HEAD` is Google's built-in test deployment and
   cannot be deleted):
   ```powershell
   Copy-Item apps-script\deploy.local.json.example apps-script\deploy.local.json
   ```
   (`deploy.local.json` is gitignored so your ID is never committed.)

2. Each time you update `Windows&OfficeLicenseManagement.js`, run:
   ```powershell
   .\apps-script\deploy.ps1 -Message "Update v4"
   ```
   This runs `selftest.js`, executes `clasp push --force`, and updates the
   existing deployment in place (`clasp deploy -i <DEPLOYMENT_ID>`) while keeping
   the `/exec` URL unchanged. Pass `-SkipTest` to skip the offline test if needed.

> **Note:** On PowerShell scripts, the endpoint URLs are placed at the top of
> both `powershell/dist/Check-License.ps1` and `powershell/dist/TM-WinCare-AIO.ps1`
> (`$global:TM_WEB_APP_URL`, `$global:TM_GOOGLE_FORM_URL`,
> `$global:TM_PREFILL_TEMPLATE`, `$global:TM_GOOGLE_SHEET_URL`) so they are easy
> to locate if you ever create a brand-new deployment.
>
> Never commit `.clasp.json`, `TM_PIN`, or deployment credentials to a public repo.

## Writing a scan, retries and rollback

Each scan is written inside one script lock. Before any write, the endpoint
checks `ScanHistory` for the request's `scanId`:

- **New `scanId`** — it upserts one `Devices` row, appends one `ScanHistory`
  row, appends the `Licenses` rows for that scan and appends one `SyncEvents`
  row. If any write or the final flush fails, it clears the rows it added, puts
  back the previous `Devices` row and returns `status = error`. The client can
  retry the same scan safely.
- **Recorded `scanId`** — it writes nothing twice and returns the recorded
  outcome with `duplicate = true` and `status = updated` (or `conflict`). A
  crash between the history write and the licence write heals here: only the
  missing `Licenses` rows are added back. No `ScanHistory`, `Devices` or
  `SyncEvents` row is added, whatever `requestId` the retry carries.
- **Same `scanId`, different `Device_ID`** — returns `status = error` and writes
  nothing. The client must send a new `scanId`.

## `Licenses` is per-scan history

`Licenses` keeps one row per Windows key candidate and per Office record for
each scan. `License_Record_ID` is `<scanId>:windows:<n>` or
`<scanId>:office:<n>`, so it is unique per scan and a retry of the same scan
cannot add a second copy. A rescan with a new `scanId` adds a new set of rows
for that scan; it does not replace the previous set. To read the current
licences of a device, use its newest `Scan_ID` (or the `Devices` row summary).

## Operator notes

- `Devices` is machine-owned: apart from `Notes`, values in columns to the right
  of `Schema_Version` that an operator adds by hand are overwritten by the next
  scan's row rewrite. Keep operator notes in `Notes`.
- A form submission that cannot get the script lock within 30 s is dropped (the
  Google Form keeps the response, so it is recoverable by re-entry).
- The `/exec` endpoint locks itself after five wrong PINs within ten minutes.
  The lock lasts ten minutes and is **global**, because Apps Script does not
  expose the caller IP: a stranger can therefore block real scans for that
  time. A correct PIN clears the counters. The state lives in the script
  properties `TM_PIN_FAILURES`, `TM_PIN_WINDOW_START` and
  `TM_PIN_LOCKED_UNTIL`; set `TM_PIN_LOCKED_UNTIL` to `0` to release a lock
  early. Still treat the deployment URL as a secret and rotate `TM_PIN` if it
  may have leaked.

## Legacy migration runbook (one-time backfill)

`migrateLegacyRows(dryRun)` copies `Danh_Sach_May` into `Devices` and
`ScanHistory`. It never writes `Licenses` (the legacy tab has no per-licence
detail) and never modifies, renames, reorders or clears `Danh_Sach_May`. The
misnamed `Key_Win_5_Cuoi` column is reduced to its last five characters; a value
that cannot be reduced is left blank and reported, so a full key never reaches a
v2 tab.

Because `Scan_ID = MIGRATED:<row number>` is positional, do not edit, insert or
reorder `Danh_Sach_May` rows until the migration has completed (dry run and
final write).

1. **Back up first.** Make a copy of the spreadsheet and export it as XLSX
   before touching anything. The legacy tab already holds full Windows **and**
   Office product keys, so both the copy and the XLSX are key-bearing files:
   treat them accordingly and never put them in shared storage.
2. Run `setupSchemaV2` so the four v2 tabs exist.
3. In the Apps Script editor run `migrateLegacyRows(true)` (the default is dry
   run; `migrateLegacyRows()` behaves the same). It writes nothing and returns a
   report: `{ dryRun, scanned, mapped, skipped, written, duplicateDeviceIds,
   conflicts }`.
4. Review `duplicateDeviceIds` and every `conflicts` line:
   - **`Device_ID ... is legacy-only`** — the row had no valid UUID, so the ID
     was hashed from `serial|model`. The legacy model column is composed
     differently from the client's `manufacturer|model` hash input, so the
     client's `HW:` value will differ. These rows will not merge with a future
     v2 scan of the same PC.
   - **`Windows partial key could not be reduced`** — the misnamed
     `Key_Win_5_Cuoi` column did not contain a recognisable 5-character token
     (or a full key to trim); the cell is left blank and the raw value is never
     copied.
   - **`Row N unresolved`** — no UUID and no board serial. The row is counted
     as skipped and not migrated. Fill in the serial in the legacy tab or accept
     the loss.
   - **`already exists in Devices`** — a live v2 row already has that
     `Device_ID`. Migration leaves it untouched (one-time backfill, not a sync).
   - **`Scan_ID ... already in ScanHistory`** — this row was migrated before;
     re-runs skip it, so the migration is idempotent.
   - **`Missing legacy column for ...`** — none of that field's known headers
     exist. The field is blank for every row; rename the legacy header if the
     data should be migrated.
5. Resolve every duplicate `Device_ID` in the legacy tab and re-run the dry run.
6. When the report shows zero `duplicateDeviceIds`, run
   `migrateLegacyRows(false)`. If duplicates still exist it writes nothing
   (`written: 0`) and says so.
7. Only then point production clients at schema v2. Keep `Danh_Sach_May` as a
   read-only rollback copy.

The dry run against a copy of the real spreadsheet is still a required manual
step: the offline selftest proves the logic and the header-alias handling, not
the actual header names in your live sheet.

## Response statuses

| status | meaning |
|---|---|
| `inserted` / `updated` | scan applied; device row and history row written. A retry of a recorded `scanId` returns `updated` with `duplicate = true` and writes nothing twice. |
| `conflict` | more than one `Devices` row has this `Device_ID`; scan recorded in `ScanHistory` (`Sync_Status = conflict`) and `SyncEvents` only |
| `invalid` | payload failed schema/field validation (`field` names the first problem) |
| `locked` | another sync held the script lock; retry |
| `error` | kill switch off, wrong/missing PIN, unsupported `schemaVersion`, missing sheet/header, or unexpected failure |

Old 1.2.0 clients send the legacy shape and are rejected with a message to
update to client v1.3.0.

## Acceptance matrix (spec §6.7)

Run these against the deployed web app before switching production clients.
`node apps-script/selftest.js` covers the tab-level behaviour offline; the
matrix below must still be run on the real sheet.

| # | Test | Expected result | Check |
|---|---|---|---|
| 1 | First scan PC-A | 1 `Devices` row, 1 `ScanHistory` row | `Schema_Version = 2`, `SyncEvents.Decision = inserted` |
| 2 | Second scan PC-A | Still 1 `Devices` row, 2 `ScanHistory` rows | `First_Seen_At` unchanged, `Last_Seen_At` advanced, `Notes` preserved |
| 3 | First scan PC-B | 2 `Devices` rows, 3 `ScanHistory` rows | distinct `Device_ID` values |
| 4 | Second scan PC-B | Still 2 `Devices` rows, 4 `ScanHistory` rows | `Decision = updated` |
| 5 | PC-A hostname changes | Same `Device_ID`; same `Devices` row updated | `Computer_Name` changes, row count does not |
| 6 | Two PCs share hostname | Two `Device_ID` rows | hostname is never the lookup key |
| 7 | UUID and serial missing | Persistent local GUID, no `N/A` collision | each machine keeps its own `Device_ID` |
| 8 | Two Office products share suffix | Both license rows retained, match marked `Ambiguous` | `Licenses` has one row per Office record |
| 9 | Apps Script returns an error | Client reports failure, not success | `status` not `inserted`/`updated` in the client output |
| 10 | Two scans arrive concurrently | No duplicate device rows | `LockService` serialises them; one may return `locked` and be retried |
| 11 | Same scan sent twice | No new `ScanHistory`, `Licenses` or `SyncEvents` rows | second response has `duplicate = true` |
| 12 | Kill switch set to `OFF` | Scan refused, nothing written | `Summary!A1` (or legacy `Thong_Ke!A1`) or `TM_KILL_SWITCH`, message names the switch |

After any manual correction of duplicate `Device_ID` rows, re-send the scan so
the conflict is resolved and recorded in `SyncEvents`.

## Local checks

```powershell
Copy-Item "apps-script\Windows&OfficeLicenseManagement.js" "$env:TEMP\tm-sheets.js"
node --check "$env:TEMP\tm-sheets.js"
node apps-script/selftest.js
```

`selftest.js` is dependency-free: it stubs `SpreadsheetApp`, `ContentService`,
`PropertiesService`, `LockService`, `Utilities`, `Session`, and `Logger` with
in-memory fakes, loads the Apps Script file, and exits non-zero on failure.
