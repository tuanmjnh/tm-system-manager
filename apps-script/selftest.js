// Dependency-free self-check for the schema v2 Apps Script endpoint.
// Run: node app-scripts/selftest.js
"use strict";

const assert = require("assert");
const crypto = require("crypto");
const fs = require("fs");
const path = require("path");

const SCRIPT_PATH = path.join(__dirname, "Windows&OfficeLicenseManagement.js");
const SOURCE = fs.readFileSync(SCRIPT_PATH, "utf8").replace(/^\uFEFF/, "");

// ---------------------------------------------------------------------------
// In-memory Google Apps Script fakes
// ---------------------------------------------------------------------------

function columnIndex(letters) {
  let index = 0;
  for (let i = 0; i < letters.length; i++) {
    index = index * 26 + (letters.charCodeAt(i) - 64);
  }
  return index;
}

class FakeRange {
  constructor(sheet, row, column, numRows, numColumns) {
    this.sheet = sheet;
    this.row = row;
    this.column = column;
    this.numRows = numRows === undefined ? 1 : numRows;
    this.numColumns = numColumns === undefined ? 1 : numColumns;
  }

  read(row, column) {
    const line = this.sheet.cells[row - 1];
    if (!line) return "";
    const value = line[column - 1];
    return value === undefined || value === null ? "" : value;
  }

  write(row, column, value) {
    while (this.sheet.cells.length < row) this.sheet.cells.push([]);
    const line = this.sheet.cells[row - 1];
    while (line.length < column) line.push("");
    line[column - 1] = value;
  }

  getValue() {
    return this.read(this.row, this.column);
  }

  setValue(value) {
    this.write(this.row, this.column, value);
  }

  getValues() {
    const out = [];
    for (let r = 0; r < this.numRows; r++) {
      const line = [];
      for (let c = 0; c < this.numColumns; c++) {
        line.push(this.read(this.row + r, this.column + c));
      }
      out.push(line);
    }
    return out;
  }

  setValues(values) {
    if (this.sheet.failSetValues) {
      throw new Error("Injected setValues failure on " + this.sheet.name);
    }
    for (let r = 0; r < values.length; r++) {
      for (let c = 0; c < values[r].length; c++) {
        this.write(this.row + r, this.column + c, values[r][c]);
      }
    }
  }

  clearContent() {
    for (let r = 0; r < this.numRows; r++) {
      for (let c = 0; c < this.numColumns; c++) {
        this.write(this.row + r, this.column + c, "");
      }
    }
  }
}

class FakeSheet {
  constructor(name) {
    this.name = name;
    this.cells = [];
    this.frozenRows = 0;
    this.failSetValues = false;
  }

  getLastRow() {
    for (let r = this.cells.length; r > 0; r--) {
      const line = this.cells[r - 1] || [];
      for (let c = 0; c < line.length; c++) {
        if (line[c] !== "" && line[c] !== null && line[c] !== undefined) return r;
      }
    }
    return 0;
  }

  getLastColumn() {
    let max = 0;
    for (let r = 0; r < this.cells.length; r++) {
      const line = this.cells[r] || [];
      for (let c = 0; c < line.length; c++) {
        if (line[c] !== "" && line[c] !== null && line[c] !== undefined) {
          if (c + 1 > max) max = c + 1;
        }
      }
    }
    return max;
  }

  getRange(row, column, numRows, numColumns) {
    if (typeof row === "string") {
      const match = /^([A-Z]+)([0-9]+)$/.exec(row);
      if (!match) throw new Error("Bad A1 notation: " + row);
      return new FakeRange(this, Number(match[2]), columnIndex(match[1]), 1, 1);
    }
    return new FakeRange(this, row, column, numRows, numColumns);
  }

  appendRow(values) {
    const target = this.getLastRow() + 1;
    this.getRange(target, 1, 1, values.length).setValues([values]);
  }

  setFrozenRows(count) {
    this.frozenRows = count;
  }

  getDataRange() {
    return new FakeRange(
      this,
      1,
      1,
      Math.max(this.getLastRow(), 1),
      Math.max(this.getLastColumn(), 1),
    );
  }

  // Test helper: returns all data rows (header excluded) as arrays.
  dataRows() {
    const out = [];
    for (let r = 2; r <= this.getLastRow(); r++) {
      out.push(this.getRange(r, 1, 1, this.getLastColumn()).getValues()[0]);
    }
    return out;
  }

  header() {
    return this.getRange(1, 1, 1, this.getLastColumn()).getValues()[0];
  }

  column(name) {
    const header = this.header();
    return header.indexOf(name);
  }

  cell(row, name) {
    return this.getRange(row, this.column(name) + 1).getValue();
  }
}

class FakeSpreadsheet {
  constructor() {
    this.sheets = [];
  }

  getSheetByName(name) {
    for (let i = 0; i < this.sheets.length; i++) {
      if (this.sheets[i].name === name) return this.sheets[i];
    }
    return null;
  }

  insertSheet(name) {
    const sheet = new FakeSheet(name);
    this.sheets.push(sheet);
    return sheet;
  }
}

function makeState() {
  return {
    properties: {},
    lockWaits: [],
    lockReleases: 0,
    lockThrows: false,
    lockHeld: false,
    flushes: 0,
    failFlush: false,
    uuids: 0,
    lastOutput: null,
  };
}

function loadEndpoint(ss, state) {
  const SpreadsheetApp = {
    openByUrl(url) {
      assert.strictEqual(url, state.expectedUrl, "openByUrl must use the module-level SS_URL");
      return ss;
    },
    flush() {
      state.flushes += 1;
      if (state.failFlush) {
        throw new Error("Injected flush failure");
      }
    },
  };
  const ContentService = {
    MimeType: { JSON: "application/json" },
    createTextOutput(content) {
      const output = {
        content: content,
        mimeType: "",
        setMimeType(type) {
          output.mimeType = type;
          return output;
        },
        getContent() {
          return output.content;
        },
      };
      state.lastOutput = output;
      return output;
    },
  };
  const PropertiesService = {
    getScriptProperties() {
      return {
        getProperty(name) {
          return Object.prototype.hasOwnProperty.call(state.properties, name)
            ? state.properties[name]
            : null;
        },
        setProperty(name, value) {
          state.properties[name] = value;
        },
      };
    },
  };
  const lock = {
    waitLock(ms) {
      state.lockWaits.push(ms);
      if (state.lockThrows) throw new Error("Timed out waiting for lock");
      state.lockHeld = true;
    },
    releaseLock() {
      state.lockReleases += 1;
      state.lockHeld = false;
    },
  };
  const LockService = {
    getScriptLock() {
      return lock;
    },
  };
  const Utilities = {
    getUuid() {
      state.uuids += 1;
      return "00000000-0000-4000-8000-" + String(state.uuids).padStart(12, "0");
    },
    formatDate(date, zone, format) {
      return date.toISOString();
    },
    DigestAlgorithm: { SHA_256: "SHA_256" },
    computeDigest(algorithm, value) {
      assert.strictEqual(algorithm, "SHA_256");
      // Apps Script returns signed bytes; keep that shape so the hex conversion is exercised.
      return Array.from(crypto.createHash("sha256").update(String(value), "utf8").digest())
        .map((byte) => (byte > 127 ? byte - 256 : byte));
    },
  };
  const Session = { getScriptTimeZone: () => "Asia/Ho_Chi_Minh" };
  const Logger = { log: () => {} };

  const factory = new Function(
    "SpreadsheetApp",
    "ContentService",
    "PropertiesService",
    "LockService",
    "Utilities",
    "Session",
    "Logger",
    SOURCE +
      "\n;return {" +
      "doPost: doPost," +
      "doGet: doGet," +
      "setupSchemaV2: setupSchemaV2," +
      "sanitizeCell_: sanitizeCell_," +
      "onFormSubmitHandler: onFormSubmitHandler," +
      "migrateLegacyRows: migrateLegacyRows," +
      "SCHEMA_V2: SCHEMA_V2" +
      "};",
  );
  return factory(
    SpreadsheetApp,
    ContentService,
    PropertiesService,
    LockService,
    Utilities,
    Session,
    Logger,
  );
}

// ---------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------

function makeEnv() {
  const ss = new FakeSpreadsheet();
  const summarySheet = ss.insertSheet("Summary");
  summarySheet.getRange("A1").setValue("ON");
  const state = makeState();
  state.expectedUrl =
    "https://docs.google.com/spreadsheets/d/1GsDhi-PbcJylNoSbZaXqtzF92ZCOe12LkASalCUdHQQ/edit";
  state.properties.TM_PIN = "2468";
  const api = loadEndpoint(ss, state);
  api.setupSchemaV2();
  return { ss, state, api };
}

function makePayload(overrides) {
  const payload = {
    schemaVersion: 2,
    requestId: "req-1",
    clientVersion: "1.3.0",
    secretPin: "2468",
    device: { deviceId: "dev-1", computerName: "PC-A" },
    scan: {
      scanId: "scan-1",
      scannedAt: "2026-12-10T09:31:00.0000000+07:00",
    },
    inventory: {
      windows: {
        ComputerName: "PC-A",
        Domain: "CORP",
        Manufacturer: "Dell Inc.",
        Model: "OptiPlex 7090",
        SystemUuid: "uuid-1",
        BaseboardManufacturer: "Foxconn",
        BaseboardModel: "0ABC12",
        BaseboardSerial: "BS-1",
        ProductName: "Windows 11 Pro",
        Version: "10.0.22631",
        Build: "22631",
        Architecture: "64-bit",
        LicenseStatus: 1,
        LicenseStatusText: "Licensed",
        LicenseChannel: "Retail",
        LicenseName: "Windows 11 Pro",
        LicenseDescription: "Windows Operating System",
        PartialProductKey: "ABCDE",
        Keys: [
          {
            KeySource: "InstalledRegistry",
            ProductName: "Win 11 Pro",
            Description: "Installed key",
            LicenseStatus: 1,
            PartialProductKey: "ABCDE",
            FullKeyAvailable: true,
            FullKey: "XXXXX-XXXXX-XXXXX-XXXXX-ABCDE",
            IsCurrentInstalledKey: true,
            MatchConfidence: "Exact",
            DetectionNotes: "matched active license",
          },
        ],
      },
      officeLicenses: [
        {
          OfficeLicenseName: "Office 16",
          OfficeLicenseDescription: "Office Professional Plus 2021",
          OfficeLicenseStatus: "---LICENSED---",
          OfficeErrorCode: "0",
          OfficePartialProductKey: "12345",
          OfficeSkuId: "sku-1",
          OfficeProductName: "Office Pro Plus 2021",
          OfficeProductId: "pid-1",
          FullKeyCandidate: "XXXXX-XXXXX-XXXXX-XXXXX-12345",
          FullKeySource: "OfficeRegistration",
          FullKeyMatchStatus: "Exact",
          OfficeInstallType: "Client",
          OfficeVersion: "16.0",
          OsppPath: "C:\\Program Files\\Microsoft Office\\Office16\\ospp.vbs",
        },
        {
          OfficeLicenseName: "Office 16",
          OfficeLicenseDescription: "Visio Professional 2021",
          OfficeLicenseStatus: "---LICENSED---",
          OfficeErrorCode: "0",
          OfficePartialProductKey: "67890",
          OfficeSkuId: "sku-2",
          OfficeProductName: "Visio Pro 2021",
          OfficeProductId: "pid-2",
          FullKeyCandidate: "",
          FullKeySource: "",
          FullKeyMatchStatus: "NoMatch",
          OfficeInstallType: "Client",
          OfficeVersion: "16.0",
          OsppPath: "",
        },
      ],
    },
    options: { updateDeviceRow: true, appendScanHistory: true, includeFullKeys: false },
  };
  return deepMerge(payload, overrides || {});
}

function deepMerge(base, patch) {
  if (!patch || typeof patch !== "object") return patch;
  const out = Array.isArray(base) ? base.slice() : Object.assign({}, base);
  Object.keys(patch).forEach((key) => {
    const value = patch[key];
    if (value && typeof value === "object" && !Array.isArray(value)) {
      out[key] = deepMerge(base && base[key] ? base[key] : {}, value);
    } else {
      out[key] = value;
    }
  });
  return out;
}

function post(api, payload) {
  const raw = typeof payload === "string" ? payload : JSON.stringify(payload);
  const output = api.doPost({ postData: { contents: raw } });
  assert.strictEqual(output.mimeType, "application/json", "every path must return JSON");
  return JSON.parse(output.getContent());
}

function countRows(ss, name) {
  return ss.getSheetByName(name).dataRows().length;
}

// A second machine, dev-2, that reports the same hostname as dev-1. Hardware
// values differ so a hostname-keyed write is visible. §6.7-3/4/6, §10.7-2/3.
function makeSecondDevicePayload(overrides) {
  return makePayload(
    deepMerge(
      {
        requestId: "req-b1",
        device: { deviceId: "dev-2", computerName: "PC-A" },
        scan: { scanId: "scan-b1", scannedAt: "2026-12-10T09:35:00.0000000+07:00" },
        inventory: {
          windows: {
            ComputerName: "PC-A",
            SystemUuid: "uuid-2",
            BaseboardSerial: "BS-2",
            PartialProductKey: "FGHIJ",
            Keys: [
              {
                KeySource: "InstalledRegistry",
                ProductName: "Win 11 Pro",
                Description: "Installed key",
                LicenseStatus: 1,
                PartialProductKey: "FGHIJ",
                FullKeyAvailable: true,
                FullKey: "XXXXX-XXXXX-XXXXX-XXXXX-FGHIJ",
                IsCurrentInstalledKey: true,
                MatchConfidence: "Exact",
                DetectionNotes: "matched active license",
              },
            ],
          },
        },
      },
      overrides || {},
    ),
  );
}

// Legacy tab headers as they exist in the wild: snake_case, Vietnamese, or both.
const LEGACY_HEADERS = [
  "Ten_May",
  "UUID_Mainboard",
  "Model_Mainboard",
  "Serial_Mainboard",
  "Phien_Ban_Win",
  "Trang_Thai_Win",
  "Key_Win_5_Cuoi",
  "Phien_Ban_Office",
  "Trang_Thai_Office",
  "Key_Office_5_Cuoi",
  "Nguon_Nhap",
  "Ghi_Chu",
  "Thoi_Gian_Check",
];

function seedLegacy(env, headers, rows) {
  const sheet = env.ss.insertSheet("Danh_Sach_May");
  sheet.getRange(1, 1, 1, headers.length).setValues([headers]);
  if (rows.length > 0) {
    sheet.getRange(2, 1, rows.length, headers.length).setValues(rows);
  }
  return sheet;
}

function snapshotAll(ss) {
  const out = {};
  ss.sheets.forEach((sheet) => {
    out[sheet.name] = JSON.parse(JSON.stringify(sheet.cells));
  });
  return out;
}

function sha256Hex(value) {
  return crypto.createHash("sha256").update(value, "utf8").digest("hex");
}

const FULL_KEY_PATTERNS = [
  /[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}/i,
  /^[A-Z0-9]{25}$/i,
];

function containsFullKey(value) {
  return FULL_KEY_PATTERNS.some((pattern) => pattern.test(String(value)));
}

function v2Cells(env) {
  const out = [];
  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    const sheet = env.ss.getSheetByName(name);
    sheet.cells.forEach((line) => {
      line.forEach((cell) => out.push(String(cell)));
    });
  });
  return out;
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

const tests = [];
function test(name, fn) {
  tests.push({ name, fn });
}

// Task 9 brief, lines 15-18. Literals on purpose: comparing against the script's
// own SCHEMA_V2 would pass a coordinated rename.
const EXPECTED_HEADERS = {
  Devices: [
    "Device_ID",
    "First_Seen_At",
    "Last_Seen_At",
    "Computer_Name",
    "Domain",
    "Manufacturer",
    "Computer_Model",
    "System_UUID",
    "Baseboard_Manufacturer",
    "Baseboard_Model",
    "Baseboard_Serial",
    "Windows_Product_Name",
    "Windows_Version",
    "Windows_Build",
    "Windows_Architecture",
    "Windows_License_Status",
    "Windows_License_Channel",
    "Windows_Partial_Key",
    "Office_Installed",
    "Office_Product_Summary",
    "Office_License_Summary",
    "Inventory_Source",
    "Last_Scan_ID",
    "Notes",
    "Schema_Version",
  ],
  ScanHistory: [
    "Scan_ID",
    "Device_ID",
    "Scanned_At",
    "Computer_Name",
    "Windows_License_Status",
    "Windows_Partial_Key",
    "Office_License_Count",
    "Office_License_Summary",
    "Hardware_Summary",
    "Sync_Status",
    "Client_Version",
    "Schema_Version",
  ],
  Licenses: [
    "License_Record_ID",
    "Scan_ID",
    "Device_ID",
    "Platform",
    "Product_Name",
    "Product_ID",
    "SKU_ID",
    "License_Name",
    "License_Description",
    "License_Status",
    "Error_Code",
    "Partial_Product_Key",
    "Full_Key_Available",
    "Full_Key_Source",
    "Full_Key_Match_Status",
    "Key_Export_Consent",
    "Detected_At",
  ],
  SyncEvents: [
    "Request_ID",
    "Device_ID",
    "Received_At",
    "Decision",
    "Row_Ref",
    "Error_Code",
    "Schema_Version",
  ],
};

test("setupSchemaV2 creates exact headers and is idempotent", () => {
  const env = makeEnv();
  const names = ["Devices", "ScanHistory", "Licenses", "SyncEvents"];
  names.forEach((name) => {
    const sheet = env.ss.getSheetByName(name);
    assert.ok(sheet, name + " tab must exist");
    assert.deepStrictEqual(
      sheet.header(),
      EXPECTED_HEADERS[name],
      name + " headers must match the brief",
    );
  });

  env.api.setupSchemaV2();
  names.forEach((name) => {
    const sheet = env.ss.getSheetByName(name);
    assert.strictEqual(sheet.getLastRow(), 1, name + " must still have exactly one header row");
    assert.deepStrictEqual(
      sheet.header(),
      EXPECTED_HEADERS[name],
      name + " headers must not be duplicated",
    );
  });
});

test("first scan inserts device, history, licenses and a sync event", () => {
  const env = makeEnv();
  const response = post(env.api, makePayload());

  assert.strictEqual(response.status, "inserted");
  assert.strictEqual(response.deviceAction, "inserted");
  assert.strictEqual(response.schemaVersion, 2);
  assert.strictEqual(response.requestId, "req-1");
  assert.strictEqual(response.deviceId, "dev-1");

  const devices = env.ss.getSheetByName("Devices");
  assert.strictEqual(devices.dataRows().length, 1);
  assert.strictEqual(response.deviceRow, 2);
  const scannedAt = "2026-12-10T09:31:00.0000000+07:00";
  // Whole row in column order. Every hardware value is distinct, so swapping any
  // two mapped fields (e.g. Manufacturer <-> Computer_Model) fails here.
  assert.deepStrictEqual(
    devices.dataRows()[0],
    [
      "dev-1", // Device_ID
      scannedAt, // First_Seen_At
      scannedAt, // Last_Seen_At
      "PC-A", // Computer_Name
      "CORP", // Domain
      "Dell Inc.", // Manufacturer
      "OptiPlex 7090", // Computer_Model
      "uuid-1", // System_UUID
      "Foxconn", // Baseboard_Manufacturer
      "0ABC12", // Baseboard_Model
      "BS-1", // Baseboard_Serial
      "Windows 11 Pro", // Windows_Product_Name
      "10.0.22631", // Windows_Version
      "22631", // Windows_Build
      "64-bit", // Windows_Architecture
      "Licensed", // Windows_License_Status
      "Retail", // Windows_License_Channel
      "ABCDE", // Windows_Partial_Key
      "Yes", // Office_Installed
      "Office Pro Plus 2021, Visio Pro 2021", // Office_Product_Summary
      "Office 16", // Office_License_Summary
      "TM-WinCare", // Inventory_Source
      "scan-1", // Last_Scan_ID
      "", // Notes
      2, // Schema_Version
    ],
    "Devices row must match the mapping in the brief, column by column",
  );

  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(history.dataRows().length, 1);
  assert.strictEqual(response.historyRow, 2);
  assert.strictEqual(history.cell(2, "Sync_Status"), "applied");
  assert.strictEqual(history.cell(2, "Hardware_Summary"), "Dell Inc. OptiPlex 7090 | Board: Foxconn 0ABC12 | Serial: BS-1");
  assert.strictEqual(history.cell(2, "Office_License_Count"), 2);

  const licenses = env.ss.getSheetByName("Licenses");
  assert.strictEqual(licenses.dataRows().length, 3, "1 Windows key + 2 Office records");
  assert.strictEqual(response.licenseRowsWritten, 3);
  assert.strictEqual(licenses.cell(2, "Platform"), "Windows");
  assert.strictEqual(licenses.cell(2, "License_Record_ID"), "scan-1:windows:1");
  // Distinct sources per row: a License_Status read from MatchConfidence would be "Exact".
  assert.strictEqual(licenses.cell(2, "Product_Name"), "Win 11 Pro");
  assert.strictEqual(licenses.cell(2, "License_Name"), "Windows 11 Pro");
  assert.strictEqual(licenses.cell(2, "License_Status"), 1);
  assert.strictEqual(licenses.cell(3, "Platform"), "Office");
  assert.strictEqual(licenses.cell(3, "License_Record_ID"), "scan-1:office:1");
  assert.strictEqual(licenses.cell(3, "Product_ID"), "pid-1");
  assert.strictEqual(licenses.cell(3, "SKU_ID"), "sku-1");
  assert.strictEqual(licenses.cell(3, "License_Name"), "Office 16");
  // `---LICENSED---` starts with "-", so sanitizeCell_ prefixes the quote by design.
  assert.strictEqual(licenses.cell(3, "License_Status"), "'---LICENSED---");
  assert.strictEqual(licenses.cell(3, "Error_Code"), "0");
  assert.strictEqual(licenses.cell(3, "Full_Key_Available"), true);
  assert.strictEqual(licenses.cell(4, "Full_Key_Available"), false, "empty candidate means no full key");
  assert.strictEqual(licenses.cell(4, "Full_Key_Match_Status"), "NoMatch");
  assert.strictEqual(licenses.cell(2, "Key_Export_Consent"), false);

  const events = env.ss.getSheetByName("SyncEvents");
  assert.strictEqual(events.dataRows().length, 1);
  assert.strictEqual(events.cell(2, "Decision"), "inserted");
  assert.strictEqual(events.cell(2, "Row_Ref"), 2);
  assert.strictEqual(events.cell(2, "Error_Code"), "");

  // The success path must acquire and release exactly once.
  assert.strictEqual(env.state.lockWaits.length, 1);
  assert.strictEqual(env.state.lockWaits[0], 30000);
  assert.strictEqual(env.state.lockReleases, 1);
  assert.strictEqual(env.state.lockHeld, false);
});

test("second scan updates the same row and preserves First_Seen_At and Notes", () => {
  const env = makeEnv();
  post(env.api, makePayload());

  const devices = env.ss.getSheetByName("Devices");
  devices.getRange(2, devices.column("Notes") + 1).setValue("kept by IT");

  const second = makePayload({
    requestId: "req-2",
    device: { computerName: "PC-A-RENAMED" },
    scan: { scanId: "scan-2", scannedAt: "2026-12-11T10:00:00.0000000+07:00" },
  });
  const response = post(env.api, second);

  assert.strictEqual(response.status, "updated");
  assert.strictEqual(response.deviceAction, "updated");
  assert.strictEqual(devices.dataRows().length, 1, "no duplicate device row");
  assert.strictEqual(devices.cell(2, "Computer_Name"), "PC-A-RENAMED");
  assert.strictEqual(devices.cell(2, "First_Seen_At"), "2026-12-10T09:31:00.0000000+07:00");
  assert.strictEqual(devices.cell(2, "Last_Seen_At"), "2026-12-11T10:00:00.0000000+07:00");
  assert.strictEqual(devices.cell(2, "Notes"), "kept by IT");
  assert.strictEqual(env.ss.getSheetByName("ScanHistory").dataRows().length, 2);

  const lastEvent = env.ss.getSheetByName("SyncEvents").dataRows().pop();
  assert.strictEqual(lastEvent[env.ss.getSheetByName("SyncEvents").column("Decision")], "updated");
});

test("a second machine with the same hostname gets its own row", () => {
  const env = makeEnv();
  post(env.api, makePayload());
  const devices = env.ss.getSheetByName("Devices");
  devices.getRange(2, devices.column("Notes") + 1).setValue("first machine note");

  const response = post(env.api, makeSecondDevicePayload());

  assert.strictEqual(response.status, "inserted");
  assert.strictEqual(response.deviceAction, "inserted");
  assert.strictEqual(devices.dataRows().length, 2, "a shared hostname is not the lookup key");
  assert.deepStrictEqual(
    devices.dataRows().map((row) => row[devices.column("Device_ID")]),
    ["dev-1", "dev-2"],
  );
  assert.deepStrictEqual(
    devices.dataRows().map((row) => row[devices.column("Computer_Name")]),
    ["PC-A", "PC-A"],
  );
  // The new machine must not rewrite the first machine's row.
  assert.strictEqual(devices.cell(2, "First_Seen_At"), "2026-12-10T09:31:00.0000000+07:00");
  assert.strictEqual(devices.cell(2, "Notes"), "first machine note");
  assert.strictEqual(devices.cell(2, "System_UUID"), "uuid-1");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 2);
});

test("a second machine's repeat scan appends history without touching the first machine", () => {
  const env = makeEnv();
  post(env.api, makePayload());
  post(
    env.api,
    makePayload({
      requestId: "req-2",
      scan: { scanId: "scan-2", scannedAt: "2026-12-11T10:00:00.0000000+07:00" },
    }),
  );
  const devices = env.ss.getSheetByName("Devices");
  devices.getRange(2, devices.column("Notes") + 1).setValue("first machine note");

  const first = post(env.api, makeSecondDevicePayload());
  assert.strictEqual(first.status, "inserted");

  const response = post(
    env.api,
    makeSecondDevicePayload({
      requestId: "req-b2",
      scan: { scanId: "scan-b2", scannedAt: "2026-12-11T11:00:00.0000000+07:00" },
    }),
  );

  assert.strictEqual(response.status, "updated");
  assert.strictEqual(response.deviceRow, 3, "dev-2 keeps its own row");
  assert.strictEqual(devices.dataRows().length, 2, "repeat scans add no device row");
  assert.strictEqual(devices.cell(3, "Device_ID"), "dev-2");
  assert.strictEqual(devices.cell(3, "Computer_Name"), "PC-A");
  assert.strictEqual(devices.cell(3, "First_Seen_At"), "2026-12-10T09:35:00.0000000+07:00");
  assert.strictEqual(devices.cell(3, "Last_Seen_At"), "2026-12-11T11:00:00.0000000+07:00");

  // dev-1's row is exactly as its own second scan left it.
  assert.strictEqual(devices.cell(2, "Device_ID"), "dev-1");
  assert.strictEqual(devices.cell(2, "First_Seen_At"), "2026-12-10T09:31:00.0000000+07:00");
  assert.strictEqual(devices.cell(2, "Last_Seen_At"), "2026-12-11T10:00:00.0000000+07:00");
  assert.strictEqual(devices.cell(2, "Notes"), "first machine note");

  assert.strictEqual(countRows(env.ss, "ScanHistory"), 4);
});

test("duplicate device ids report a conflict, write history only, and never duplicate rows", () => {
  const env = makeEnv();
  post(env.api, makePayload());

  const devices = env.ss.getSheetByName("Devices");
  // Pre-seed a second row with the same Device_ID.
  devices.appendRow(devices.getRange(2, 1, 1, devices.getLastColumn()).getValues()[0]);
  assert.strictEqual(devices.dataRows().length, 2);
  const licensesBefore = countRows(env.ss, "Licenses");

  const response = post(
    env.api,
    makePayload({
      requestId: "req-conflict",
      scan: { scanId: "scan-conflict", scannedAt: "2026-12-12T08:00:00.0000000+07:00" },
    }),
  );

  assert.strictEqual(response.status, "conflict");
  assert.strictEqual(response.deviceAction, "conflict");
  assert.ok(
    typeof response.message === "string" && response.message.length > 0,
    "conflict must explain itself to the operator",
  );
  assert.ok(/merge/i.test(response.message), "message must say a human has to merge the rows");
  assert.strictEqual(devices.dataRows().length, 2, "conflict writes no Devices row");
  assert.strictEqual(countRows(env.ss, "Licenses"), licensesBefore, "conflict writes no Licenses row");

  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(history.dataRows().length, 2);
  assert.strictEqual(history.cell(history.getLastRow(), "Sync_Status"), "conflict");

  const events = env.ss.getSheetByName("SyncEvents");
  assert.strictEqual(events.cell(events.getLastRow(), "Decision"), "conflict");
});

test("wrong PIN or missing TM_PIN is refused with nothing written", () => {
  const env = makeEnv();
  const wrong = post(env.api, makePayload({ secretPin: "0000" }));
  assert.strictEqual(wrong.status, "error");
  assert.ok(/PIN/i.test(wrong.message), "message should mention the PIN");

  delete env.state.properties.TM_PIN;
  const unset = post(env.api, makePayload({ secretPin: "2468" }));
  assert.strictEqual(unset.status, "error");
  assert.ok(/TM_PIN|README/i.test(unset.message), "message should point at setup docs");

  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must stay empty");
  });
  assert.strictEqual(env.state.lockWaits.length, 0, "PIN is checked before the lock");
});

test("blank TM_PIN (empty string) is refused with nothing written", () => {
  const env = makeEnv();
  env.state.properties.TM_PIN = "";
  const response = post(env.api, makePayload({ secretPin: "" }));
  assert.strictEqual(response.status, "error");
  assert.ok(/TM_PIN|README/i.test(response.message), "message should point at setup docs");

  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must stay empty");
  });
  assert.strictEqual(env.state.lockWaits.length, 0, "PIN is checked before the lock");
});

test("five wrong PINs lock the endpoint for ten minutes", () => {
  const env = makeEnv();
  for (let i = 0; i < 5; i++) {
    const wrong = post(env.api, makePayload({ secretPin: "0000" }));
    assert.strictEqual(wrong.status, "error");
  }
  const locked = post(env.api, makePayload({ secretPin: "2468" }));
  assert.strictEqual(locked.status, "error", "the right PIN is refused while locked");
  assert.ok(/phut/.test(locked.message), "the lockout must say how long to wait");
  assert.ok(
    Number(env.state.properties.TM_PIN_LOCKED_UNTIL) > Date.now(),
    "the lockout must be recorded in the future",
  );

  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must stay empty");
  });
  assert.strictEqual(env.state.lockWaits.length, 0, "the PIN is checked before the lock");
});

test("a correct PIN clears the failure counter", () => {
  const env = makeEnv();
  for (let i = 0; i < 4; i++) {
    post(env.api, makePayload({ secretPin: "0000" }));
  }
  const first = post(env.api, makePayload());
  assert.strictEqual(first.status, "inserted");
  assert.strictEqual(env.state.properties.TM_PIN_FAILURES, "0");

  for (let i = 0; i < 4; i++) {
    post(env.api, makePayload({ requestId: "req-2", secretPin: "0000" }));
  }
  const second = post(
    env.api,
    makePayload({
      requestId: "req-2",
      scan: { scanId: "scan-2", scannedAt: "2026-12-10T10:00:00.0000000+07:00" },
    }),
  );
  assert.strictEqual(second.status, "updated", "four failures after a success must not lock");
});

test("the lockout expires when its time passes", () => {
  const env = makeEnv();
  env.state.properties.TM_PIN_LOCKED_UNTIL = String(Date.now() - 1000);
  const response = post(env.api, makePayload());
  assert.strictEqual(response.status, "inserted");
  assert.strictEqual(env.state.properties.TM_PIN_LOCKED_UNTIL, "0");
});

test("a form submission appends one unresolved ScanHistory row under the lock", () => {
  const env = makeEnv();
  const answers = {
    "Tên máy tính (Ten_May)": "PC-FORM",
    "UUID Mainboard": "uuid-form",
    "Hãng & Model Mainboard": "ASUS PRIME",
    "Serial Mainboard": "serial-form",
    "Phiên bản Windows": "Windows 11",
    "Trạng thái Windows": "Da kich hoat",
    "5 ký tự cuối Key Windows": "ZZZZZ",
    "Phiên bản Office": "Office 2021",
    "Trạng thái Office": "Da kich hoat",
    "5 ký tự cuối Key Office": "YYYYY",
    "Ghi chú": "form note",
  };
  const event = {
    response: {
      getItemResponses() {
        return Object.keys(answers).map((title) => ({
          getItem: () => ({ getTitle: () => title }),
          getResponse: () => answers[title],
        }));
      },
    },
  };

  env.api.onFormSubmitHandler(event);

  assert.strictEqual(countRows(env.ss, "Devices"), 0, "form path must not touch Devices");
  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(history.dataRows().length, 1);
  assert.strictEqual(history.cell(2, "Device_ID"), "UNRESOLVED:FORM");
  assert.strictEqual(history.cell(2, "Sync_Status"), "unresolved");
  assert.strictEqual(history.cell(2, "Schema_Version"), 2);
  assert.strictEqual(history.cell(2, "Scan_ID").length, 36, "generated UUID");
  assert.strictEqual(history.cell(2, "Computer_Name"), "PC-FORM");
  assert.strictEqual(history.cell(2, "Windows_Partial_Key"), "ZZZZZ");
  assert.strictEqual(history.cell(2, "Office_License_Count"), 1);
  assert.strictEqual(history.cell(2, "Office_License_Summary"), "Office 2021, Da kich hoat");

  assert.strictEqual(env.state.lockWaits.length, 1);
  assert.strictEqual(env.state.lockWaits[0], 30000);
  assert.strictEqual(env.state.lockReleases, 1);
  assert.strictEqual(env.state.lockHeld, false);
});

test("sanitizeCell_ neutralises formulas and leaves numbers alone", () => {
  const env = makeEnv();
  const sanitized = env.api.sanitizeCell_("=cmd|calc");
  assert.strictEqual(typeof sanitized, "string");
  assert.strictEqual(sanitized.charAt(0), "'");
  assert.strictEqual(env.api.sanitizeCell_(42), 42);
  assert.strictEqual(env.api.sanitizeCell_(true), true);
  assert.strictEqual(env.api.sanitizeCell_("plain"), "plain");
});

test("a deleted header returns an error naming it instead of throwing", () => {
  const env = makeEnv();
  const devices = env.ss.getSheetByName("Devices");
  devices.getRange(1, devices.column("Notes") + 1).setValue("");

  let response;
  assert.doesNotThrow(() => {
    response = post(env.api, makePayload());
  });
  assert.strictEqual(response.status, "error");
  assert.ok(
    response.message.indexOf("Missing header: Notes") !== -1,
    "unexpected message: " + response.message,
  );
  assert.strictEqual(countRows(env.ss, "Devices"), 0, "no partial device write");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 0, "no partial history write");
  assert.strictEqual(countRows(env.ss, "Licenses"), 0, "no partial license write");

  // A writer-side error must still release the lock exactly once.
  assert.strictEqual(env.state.lockWaits.length, 1);
  assert.strictEqual(env.state.lockReleases, 1);
  assert.strictEqual(env.state.lockHeld, false);
});

test("legacy schemaVersion and missing fields are rejected", () => {
  const env = makeEnv();
  const legacy = post(env.api, makePayload({ schemaVersion: 1 }));
  assert.strictEqual(legacy.status, "error");
  assert.ok(/1\.3\.0/.test(legacy.message), "must tell the operator to update the client");

  const noName = post(env.api, makePayload({ device: { computerName: "  " } }));
  assert.strictEqual(noName.status, "invalid");
  assert.strictEqual(noName.field, "device.computerName");

  const noScan = post(env.api, makePayload({ scan: { scanId: "" } }));
  assert.strictEqual(noScan.status, "invalid");
  assert.strictEqual(noScan.field, "scan.scanId");

  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must stay empty");
  });
});

test("lock timeout returns status locked without releasing an unheld lock", () => {
  const env = makeEnv();
  env.state.lockThrows = true;
  const response = post(env.api, makePayload());
  assert.strictEqual(response.status, "locked");
  assert.strictEqual(env.state.lockWaits[0], 30000);
  assert.strictEqual(env.state.lockReleases, 0);
  assert.strictEqual(countRows(env.ss, "Devices"), 0);
});

test("responses never echo the PIN or a full key", () => {
  const env = makeEnv();
  const output = post(env.api, makePayload());
  const raw = JSON.stringify(output);
  assert.strictEqual(raw.indexOf("2468"), -1, "PIN must not be echoed");
  assert.strictEqual(raw.indexOf("XXXXX-XXXXX"), -1, "full/masked key must not be echoed");
  assert.strictEqual(raw.indexOf("12345"), -1, "masked key suffix must not be echoed");
});

// ---------------------------------------------------------------------------
// POST retry safety
// ---------------------------------------------------------------------------

test("a retry of the same scanId writes no duplicate rows", () => {
  const env = makeEnv();
  const first = post(env.api, makePayload());
  assert.strictEqual(first.status, "inserted");

  const devices = env.ss.getSheetByName("Devices");
  devices.getRange(2, devices.column("Notes") + 1).setValue("kept");
  const historyRows = countRows(env.ss, "ScanHistory");
  const licenseRows = countRows(env.ss, "Licenses");
  const eventRows = countRows(env.ss, "SyncEvents");

  const retry = post(env.api, makePayload());
  assert.strictEqual(retry.status, "updated");
  assert.strictEqual(retry.duplicate, true);
  assert.strictEqual(retry.historyRow, first.historyRow);
  assert.strictEqual(retry.licenseRowsWritten, 0);
  assert.strictEqual(countRows(env.ss, "ScanHistory"), historyRows);
  assert.strictEqual(countRows(env.ss, "Licenses"), licenseRows);
  assert.strictEqual(countRows(env.ss, "SyncEvents"), eventRows);
  assert.strictEqual(devices.cell(2, "Notes"), "kept");
});

test("a retry repairs missing licence rows without duplicating history", () => {
  const env = makeEnv();
  post(env.api, makePayload());
  const licenses = env.ss.getSheetByName("Licenses");
  licenses.getRange(2, 1, 3, licenses.getLastColumn()).clearContent();
  assert.strictEqual(countRows(env.ss, "Licenses"), 0);
  const historyRows = countRows(env.ss, "ScanHistory");

  const retry = post(env.api, makePayload());
  assert.strictEqual(retry.duplicate, true);
  assert.strictEqual(retry.licenseRowsWritten, 3);
  assert.strictEqual(countRows(env.ss, "Licenses"), 3);
  assert.strictEqual(countRows(env.ss, "ScanHistory"), historyRows);
  assert.strictEqual(licenses.cell(2, "License_Record_ID"), "scan-1:windows:1");
});

test("a rescan with a new scanId appends a new licence history set", () => {
  const env = makeEnv();
  post(env.api, makePayload());
  assert.strictEqual(countRows(env.ss, "Licenses"), 3);

  const second = post(
    env.api,
    makePayload({
      requestId: "req-2",
      scan: { scanId: "scan-2", scannedAt: "2026-12-11T10:00:00.0000000+07:00" },
    }),
  );
  assert.strictEqual(second.status, "updated");
  assert.strictEqual(second.licenseRowsWritten, 3);
  assert.strictEqual(countRows(env.ss, "Licenses"), 6);
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 2);
});

test("a different device cannot reuse a recorded scanId", () => {
  const env = makeEnv();
  post(env.api, makePayload());

  const response = post(
    env.api,
    makePayload({ device: { deviceId: "dev-2", computerName: "PC-B" } }),
  );
  assert.strictEqual(response.status, "error");
  assert.ok(/scanId/.test(response.message), "the error must name the scanId");
  assert.strictEqual(countRows(env.ss, "Devices"), 1);
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 1);
});

test("a failed ScanHistory write rolls the whole scan back", () => {
  const env = makeEnv();
  env.ss.getSheetByName("ScanHistory").failSetValues = true;

  const response = post(env.api, makePayload());
  assert.strictEqual(response.status, "error");
  assert.ok(/Rolled back/.test(response.message));
  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must be clean after rollback");
  });
});

test("a failed Licenses write rolls the whole scan back", () => {
  const env = makeEnv();
  env.ss.getSheetByName("Licenses").failSetValues = true;

  const response = post(env.api, makePayload());
  assert.strictEqual(response.status, "error");
  assert.ok(/Rolled back/.test(response.message), "the error must report the rollback");
  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must be clean after rollback");
  });
  assert.strictEqual(env.state.lockHeld, false);
});

test("a failed SyncEvents write rolls back and the retry succeeds", () => {
  const env = makeEnv();
  const events = env.ss.getSheetByName("SyncEvents");
  events.failSetValues = true;

  const failed = post(env.api, makePayload());
  assert.strictEqual(failed.status, "error");
  ["Devices", "ScanHistory", "Licenses", "SyncEvents"].forEach((name) => {
    assert.strictEqual(countRows(env.ss, name), 0, name + " must be clean after rollback");
  });

  events.failSetValues = false;
  const retry = post(env.api, makePayload());
  assert.strictEqual(retry.status, "inserted");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 1);
  assert.strictEqual(countRows(env.ss, "Licenses"), 3);
});

// ---------------------------------------------------------------------------
// Kill switch
// ---------------------------------------------------------------------------

test("the kill switch reads Summary!A1 (with Thong_Ke fallback) and falls back to TM_KILL_SWITCH", () => {
  const env = makeEnv();
  env.ss.getSheetByName("Summary").getRange("A1").setValue("OFF");
  const off = post(env.api, makePayload());
  assert.strictEqual(off.status, "error");
  assert.ok(/paused|TAM KHOA/i.test(off.message));
  assert.strictEqual(countRows(env.ss, "Devices"), 0);

  // Unconfigured means closed: a blank cell and no property must not open it.
  env.ss.getSheetByName("Summary").getRange("A1").setValue("");
  const unconfigured = post(env.api, makePayload());
  assert.strictEqual(unconfigured.status, "error", "an unconfigured switch stays closed");
  assert.ok(/paused|TAM KHOA/i.test(unconfigured.message));
  assert.strictEqual(countRows(env.ss, "Devices"), 0);

  env.state.properties.TM_KILL_SWITCH = "ON";
  assert.strictEqual(
    post(env.api, makePayload()).status,
    "inserted",
    "TM_KILL_SWITCH=ON opens the endpoint when A1 is blank",
  );

  const noSheet = makeEnv();
  noSheet.ss.sheets = noSheet.ss.sheets.filter((sheet) => sheet.name !== "Summary");
  assert.strictEqual(
    post(noSheet.api, makePayload()).status,
    "error",
    "a missing Summary tab keeps the endpoint closed",
  );
  noSheet.state.properties.TM_KILL_SWITCH = "ON";
  assert.strictEqual(post(noSheet.api, makePayload()).status, "inserted");

  const offByProperty = makeEnv();
  offByProperty.state.properties.TM_KILL_SWITCH = "OFF";
  offByProperty.ss.getSheetByName("Summary").getRange("A1").setValue("");
  const refused = post(offByProperty.api, makePayload());
  assert.strictEqual(refused.status, "error");
  assert.ok(/TM_KILL_SWITCH/.test(refused.message), "the refusal must name the switch");
});

// ---------------------------------------------------------------------------
// Legacy migration
// ---------------------------------------------------------------------------

test("migrateLegacyRows dry run reports counts and writes nothing", () => {
  const env = makeEnv();
  const legacy = seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "{ABCDEF12-3456-7890-ABCD-EF1234567890}",
      "MODEL-1",
      "SN-1",
      "Windows 11 Pro",
      "Licensed",
      "ABCDE",
      "Office 2021",
      "Da kich hoat",
      "YYYYY",
      "Manual",
      "ok",
      "2026-01-02T03:04:05",
    ],
    ["", "", "", "", "", "", "", "", "", "", "", "", ""],
    ["PC-2", "", "MODEL-2", "SN-2", "Windows 10", "Licensed", "", "", "Chua cai", "", "", "", ""],
  ]);
  const before = snapshotAll(env.ss);

  const report = env.api.migrateLegacyRows();
  assert.strictEqual(report.dryRun, true, "no argument means dry run");
  assert.strictEqual(report.scanned, 3);
  assert.strictEqual(report.mapped, 2);
  assert.strictEqual(report.skipped, 1, "the all-blank middle row is skipped");
  assert.strictEqual(report.written, 0);
  assert.strictEqual(report.duplicateDeviceIds.length, 0);
  assert.ok(
    report.conflicts.some((line) => line.indexOf("legacy-only") !== -1),
    "HW rows must carry the no-merge caveat",
  );

  const second = env.api.migrateLegacyRows(true);
  assert.strictEqual(second.written, 0);
  assert.deepStrictEqual(snapshotAll(env.ss), before, "dry run must not touch any tab");
  assert.strictEqual(legacy.dataRows().length, 3, "reader saw the three data rows");
});

test("migrateLegacyRows derives UUID, HW and LEGACY ids from the ladder", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "ABCDEF12-3456-7890-ABCD-EF1234567890",
      "MODEL-1",
      "SN-1",
      "Windows 11 Pro",
      "Licensed",
      "ABCDE",
      "",
      "",
      "",
      "",
      "",
      "2026-01-02T03:04:05",
    ],
    [
      "PC-2",
      "",
      " MODEL-3 ",
      " SN-3 ",
      "Windows 10",
      "Licensed",
      "",
      "",
      "",
      "",
      "",
      "",
      "",
    ],
    [
      "PC-4",
      "",
      "MODEL-4",
      "SN-4",
      "Windows 10",
      "Licensed",
      "",
      "",
      "",
      "",
      "",
      "",
      "",
    ],
    ["PC-3", "", "", "", "", "", "", "", "", "", "", "", ""],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.scanned, 4);
  assert.strictEqual(report.mapped, 3);
  assert.strictEqual(report.skipped, 1, "no material means LEGACY:<row> and skipped");

  const devices = env.ss.getSheetByName("Devices");
  assert.strictEqual(devices.dataRows().length, 3);
  assert.strictEqual(
    devices.cell(2, "Device_ID"),
    "UUID:abcdef12-3456-7890-abcd-ef1234567890",
  );
  assert.strictEqual(
    devices.cell(3, "Device_ID"),
    "HW:" + sha256Hex("sn-3|model-3"),
    "HW id hashes serial|model, lowercased and trimmed",
  );
  assert.strictEqual(devices.cell(3, "Baseboard_Model"), "MODEL-3");
  assert.strictEqual(
    report.conflicts.filter((line) => line.indexOf("legacy-only") !== -1).length,
    2,
    "exactly one caveat per HW row",
  );

  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(history.cell(2, "Scan_ID"), "MIGRATED:2");
  assert.strictEqual(history.cell(3, "Scan_ID"), "MIGRATED:3");
  assert.strictEqual(history.cell(4, "Scan_ID"), "MIGRATED:4");
  assert.strictEqual(history.cell(3, "Hardware_Summary"), "Board: MODEL-3 | Serial: SN-3");
});

test("migrateLegacyRows blocks the write when two rows share a Device_ID", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    ["PC-1", "ABCDEF12-3456-7890-ABCD-EF1234567890", "M", "S", "", "", "", "", "", "", "", "", ""],
    ["PC-2", "abcdef12-3456-7890-abcd-ef1234567890", "M", "S", "", "", "", "", "", "", "", "", ""],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.duplicateDeviceIds.length, 1);
  assert.deepStrictEqual(report.duplicateDeviceIds[0].rows, [2, 3]);
  assert.strictEqual(
    report.duplicateDeviceIds[0].deviceId,
    "UUID:abcdef12-3456-7890-abcd-ef1234567890",
  );
  assert.strictEqual(report.written, 0);
  assert.strictEqual(countRows(env.ss, "Devices"), 0, "duplicates must write nothing");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 0);
});

test("migrateLegacyRows writes one Devices and ScanHistory row per accepted row", () => {
  const env = makeEnv();
  const legacy = seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "MODEL-1",
      "SN-1",
      "Windows 11 Pro",
      "Licensed",
      "ABCDE",
      "Office 2021",
      "Da kich hoat",
      "YYYYY",
      "Manual",
      "note one",
      "2026-01-02T03:04:05",
    ],
    [
      "PC-2",
      "66666666-7777-4888-8999-000000000000",
      "MODEL-2",
      "SN-2",
      "Windows 10",
      "Licensed",
      "",
      "",
      "Chua cai",
      "",
      "",
      "note two",
      "2026-01-03T04:05:06",
    ],
  ]);
  const before = snapshotAll(env.ss);

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.dryRun, false);
  assert.strictEqual(report.written, 2);
  assert.strictEqual(countRows(env.ss, "Licenses"), 0, "legacy has no licence detail");

  const devices = env.ss.getSheetByName("Devices");
  assert.strictEqual(devices.dataRows().length, 2);
  assert.strictEqual(devices.cell(2, "First_Seen_At"), "2026-01-02T03:04:05");
  assert.strictEqual(devices.cell(2, "Last_Seen_At"), "2026-01-02T03:04:05");
  assert.strictEqual(devices.cell(2, "Computer_Name"), "PC-1");
  assert.strictEqual(devices.cell(2, "Office_Installed"), "Yes");
  assert.strictEqual(devices.cell(2, "Office_Product_Summary"), "Office 2021");
  assert.strictEqual(devices.cell(2, "Inventory_Source"), "Legacy import");
  assert.strictEqual(devices.cell(2, "Last_Scan_ID"), "MIGRATED:2");
  assert.strictEqual(devices.cell(2, "Schema_Version"), 2);
  assert.strictEqual(devices.cell(2, "Notes"), "note one");
  assert.strictEqual(devices.cell(3, "Office_Installed"), "No", "Chua cai means not installed");

  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(history.dataRows().length, 2);
  assert.strictEqual(history.cell(2, "Sync_Status"), "migrated");
  assert.strictEqual(history.cell(2, "Client_Version"), "legacy");
  assert.strictEqual(history.cell(2, "Office_License_Count"), 0);
  assert.strictEqual(history.cell(2, "Schema_Version"), 2);
  assert.strictEqual(countRows(env.ss, "SyncEvents"), 0, "migration writes no SyncEvents");

  assert.deepStrictEqual(
    JSON.parse(JSON.stringify(legacy.cells)),
    before["Danh_Sach_May"],
    "Danh_Sach_May must be read-only",
  );
});

test("migrateLegacyRows is idempotent on a second write run", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    ["PC-1", "11111111-2222-4333-8444-555555555555", "M", "SN-1", "", "", "", "", "", "", "", "", ""],
    ["PC-2", "66666666-7777-4888-8999-000000000000", "M", "SN-2", "", "", "", "", "", "", "", "", ""],
  ]);

  assert.strictEqual(env.api.migrateLegacyRows(false).written, 2);
  const historyRows = countRows(env.ss, "ScanHistory");
  const deviceRows = countRows(env.ss, "Devices");

  const second = env.api.migrateLegacyRows(false);
  assert.strictEqual(second.written, 0, "MIGRATED:<row> Scan_IDs are already present");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), historyRows);
  assert.strictEqual(countRows(env.ss, "Devices"), deviceRows);
});

test("migrateLegacyRows never overwrites an existing Devices row", () => {
  const env = makeEnv();
  const devices = env.ss.getSheetByName("Devices");
  const seeded = EXPECTED_HEADERS.Devices.map(() => "");
  seeded[EXPECTED_HEADERS.Devices.indexOf("Device_ID")] =
    "UUID:11111111-2222-4333-8444-555555555555";
  seeded[EXPECTED_HEADERS.Devices.indexOf("Computer_Name")] = "MANUAL-PC";
  seeded[EXPECTED_HEADERS.Devices.indexOf("Notes")] = "keep me";
  devices
    .getRange(devices.getLastRow() + 1, 1, 1, seeded.length)
    .setValues([seeded]);

  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "Windows 11",
      "Licensed",
      "",
      "",
      "",
      "",
      "",
      "",
      "",
    ],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.written, 0);
  assert.ok(
    report.conflicts.some((line) => line.indexOf("already exists in Devices") !== -1),
    "the skip must be reported",
  );
  assert.strictEqual(countRows(env.ss, "Devices"), 1, "no second row");
  assert.strictEqual(devices.cell(2, "Computer_Name"), "MANUAL-PC");
  assert.strictEqual(devices.cell(2, "Notes"), "keep me");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 0, "skipped rows add no history");
});

test("migrateLegacyRows resolves Vietnamese and snake_case header aliases", () => {
  const env = makeEnv();
  const headers = [
    "Tên máy tính (Ten_May)",
    "UUID Mainboard",
    "Hãng & Model Mainboard",
    "Serial Mainboard",
    "Phiên bản Windows",
    "Trạng thái Windows",
    "5 ký tự cuối Key Windows",
    "Phiên bản Office",
    "Trạng thái Office",
    "5 ký tự cuối Key Office",
    "Nguồn nhập",
    "Ghi chú",
    "Thời gian check",
  ];
  seedLegacy(env, headers, [
    [
      "PC-VN",
      "12345678-1234-4321-8765-123456789abc",
      "ASUS PRIME",
      "SER-VN",
      "Windows 11",
      "Kich hoat",
      "AAAAA",
      "Office 2021",
      "Da kich hoat",
      "BBBBB",
      "Form",
      "ghi chu VN",
      "2026-02-03T04:05:06",
    ],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.written, 1);
  assert.strictEqual(report.conflicts.length, 0, "every concept resolved");
  const devices = env.ss.getSheetByName("Devices");
  assert.strictEqual(devices.cell(2, "Computer_Name"), "PC-VN");
  assert.strictEqual(devices.cell(2, "Baseboard_Model"), "ASUS PRIME");
  assert.strictEqual(devices.cell(2, "Notes"), "ghi chu VN");
  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(history.cell(2, "Windows_Partial_Key"), "AAAAA");
  assert.strictEqual(history.cell(2, "Office_License_Summary"), "Office 2021");
});

test("migrated cells still go through sanitizeCell_", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "",
      "",
      "",
      "",
      "",
      "",
      "",
      "=cmd|calc",
      "",
    ],
  ]);

  env.api.migrateLegacyRows(false);
  assert.strictEqual(
    env.ss.getSheetByName("Devices").cell(2, "Notes"),
    "'=cmd|calc",
    "formula must be inert",
  );
});

test("migrateLegacyRows reduces the misnamed Windows key column to five characters", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "Win 11",
      "Licensed",
      "Active: AAAAA-BBBBB-CCCCC-DDDDD-EEEEE | OEM-BIOS: FFFFF-GGGGG-HHHHH-IIIII-JJJJJ",
      "",
      "",
      "",
      "",
      "",
    ],
    [
      "PC-2",
      "66666666-7777-4888-8999-000000000000",
      "M",
      "SN-2",
      "Win 11",
      "Licensed",
      "5-Cuoi: ZZZZZ",
      "",
      "",
      "",
      "",
      "",
    ],
    [
      "PC-3",
      "22222222-3333-4444-8555-666666666666",
      "M",
      "SN-3",
      "Win 11",
      "Licensed",
      "N/A",
      "",
      "",
      "",
      "",
      "",
    ],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.written, 3);

  const devices = env.ss.getSheetByName("Devices");
  const history = env.ss.getSheetByName("ScanHistory");
  assert.strictEqual(devices.cell(2, "Windows_Partial_Key"), "EEEEE");
  assert.strictEqual(history.cell(2, "Windows_Partial_Key"), "EEEEE");
  assert.strictEqual(devices.cell(3, "Windows_Partial_Key"), "ZZZZZ");
  assert.strictEqual(history.cell(3, "Windows_Partial_Key"), "ZZZZZ");
  assert.strictEqual(devices.cell(4, "Windows_Partial_Key"), "");
  assert.strictEqual(history.cell(4, "Windows_Partial_Key"), "");

  // The invariant: no v2 cell may ever hold a full 25-character product key.
  v2Cells(env).forEach((cell) => {
    assert.ok(
      !containsFullKey(cell),
      "v2 cells must not contain a full product key: " + cell,
    );
  });
});

test("an unreducible legacy Windows key is blanked without leaking the raw value", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "Win 11",
      "Licensed",
      "Active: AAAAA-BBBBB-CCCCC-DDDDD",
      "",
      "",
      "",
      "",
      "",
    ],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.ok(
    report.conflicts.some((line) => line.indexOf("could not be reduced") !== -1),
    "the operator must be told",
  );
  assert.strictEqual(
    JSON.stringify(report).indexOf("AAAAA"),
    -1,
    "the raw value must never appear in the report",
  );
  assert.strictEqual(env.ss.getSheetByName("Devices").cell(2, "Windows_Partial_Key"), "");
  assert.strictEqual(countRows(env.ss, "Devices"), 1, "the row is still migrated");
});

test("a Date legacy timestamp is written as an ISO string", () => {
  const env = makeEnv();
  const stamp = new Date("2026-03-04T05:06:07.000Z");
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "Win 11",
      "Licensed",
      "ABCDE",
      "",
      "",
      "",
      "",
      "",
      stamp,
    ],
  ]);

  env.api.migrateLegacyRows(false);
  assert.strictEqual(env.ss.getSheetByName("Devices").cell(2, "First_Seen_At"), stamp.toISOString());
  assert.strictEqual(
    env.ss.getSheetByName("ScanHistory").cell(2, "Scanned_At"),
    stamp.toISOString(),
  );
});

test("a ScanHistory write failure rolls back both tabs and the re-run is safe", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    ["PC-1", "11111111-2222-4333-8444-555555555555", "M", "SN-1", "", "", "", "", "", "", "", "", ""],
    ["PC-2", "66666666-7777-4888-8999-000000000000", "M", "SN-2", "", "", "", "", "", "", "", "", ""],
  ]);
  env.ss.getSheetByName("ScanHistory").failSetValues = true;

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.written, 0);
  assert.ok(
    report.conflicts.some((line) => line.indexOf("Rolled back: Devices, ScanHistory") !== -1),
    "the conflict must say what was rolled back",
  );
  assert.strictEqual(countRows(env.ss, "Devices"), 0, "no Devices residue");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 0);

  env.ss.getSheetByName("ScanHistory").failSetValues = false;
  const retry = env.api.migrateLegacyRows(false);
  assert.strictEqual(retry.written, 2, "a healthy re-run migrates the full set");
  assert.strictEqual(countRows(env.ss, "Devices"), 2);
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 2);
});

test("a flush failure rolls back both tabs and the re-run is safe", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    ["PC-1", "11111111-2222-4333-8444-555555555555", "M", "SN-1", "", "", "", "", "", "", "", "", ""],
    ["PC-2", "66666666-7777-4888-8999-000000000000", "M", "SN-2", "", "", "", "", "", "", "", "", ""],
  ]);
  env.state.failFlush = true;

  const report = env.api.migrateLegacyRows(false);
  assert.strictEqual(report.written, 0);
  assert.ok(
    report.conflicts.some((line) => line.indexOf("Rolled back: Devices, ScanHistory") !== -1),
    "both successful writes must be undone",
  );
  assert.strictEqual(countRows(env.ss, "Devices"), 0, "Devices must not survive a flush failure");
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 0, "ScanHistory must not survive either");

  env.state.failFlush = false;
  const retry = env.api.migrateLegacyRows(false);
  assert.strictEqual(retry.written, 2, "the split-write trap must be gone");
  assert.strictEqual(countRows(env.ss, "Devices"), 2);
  assert.strictEqual(countRows(env.ss, "ScanHistory"), 2);
});

test("migrateLegacyRows locks only the write path", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    ["PC-1", "11111111-2222-4333-8444-555555555555", "M", "SN-1", "", "", "", "", "", "", "", "", ""],
  ]);

  const dry = env.api.migrateLegacyRows();
  assert.strictEqual(dry.written, 0);
  assert.strictEqual(env.state.lockWaits.length, 0, "dry run must be lock-free");
  assert.strictEqual(env.state.lockReleases, 0);

  const write = env.api.migrateLegacyRows(false);
  assert.strictEqual(write.written, 1);
  assert.strictEqual(env.state.lockWaits.length, 1);
  assert.strictEqual(env.state.lockWaits[0], 30000);
  assert.strictEqual(env.state.lockReleases, 1, "exactly one release");
  assert.strictEqual(env.state.lockHeld, false);
});

test("a 20-character legacy token is blanked", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "",
      "",
      "ABCDE12345FGHIJ67890",
      "",
      "",
      "",
      "",
      "",
    ],
  ]);

  const report = env.api.migrateLegacyRows(false);
  assert.ok(
    report.conflicts.some((line) => line.indexOf("could not be reduced") !== -1),
    "20 chars is not a valid shape",
  );
  assert.strictEqual(env.ss.getSheetByName("Devices").cell(2, "Windows_Partial_Key"), "");
  assert.ok(
    report.conflicts.every((line) => line.indexOf("ABCDE12345FGHIJ67890") === -1),
    "no leak",
  );
});

test("lowercase and dashless legacy keys are reduced, and the invariant is case-insensitive", () => {
  const env = makeEnv();
  seedLegacy(env, LEGACY_HEADERS, [
    [
      "PC-1",
      "11111111-2222-4333-8444-555555555555",
      "M",
      "SN-1",
      "",
      "",
      "abcde-fghij-klmno-pqrst-uvwxy",
      "",
      "",
      "",
      "",
      "",
    ],
    [
      "PC-2",
      "66666666-7777-4888-8999-000000000000",
      "M",
      "SN-2",
      "",
      "",
      "abcde12345fghij67890klmno",
      "",
      "",
      "",
      "",
      "",
    ],
  ]);

  env.api.migrateLegacyRows(false);
  const devices = env.ss.getSheetByName("Devices");
  assert.strictEqual(devices.cell(2, "Windows_Partial_Key"), "UVWXY");
  assert.strictEqual(devices.cell(3, "Windows_Partial_Key"), "KLMNO");
  v2Cells(env).forEach((cell) => {
    assert.ok(!containsFullKey(cell), "no full key in any v2 cell: " + cell);
  });

  // The invariant itself must catch the leak shapes, not just the uppercase one.
  assert.ok(containsFullKey("abcde-fghij-klmno-pqrst-uvwxy"), "lowercase dashed key");
  assert.ok(containsFullKey("abcdefghijklmnopqrstuvwxy"), "dashless 25-char key");
  assert.ok(!containsFullKey("HW:" + sha256Hex("x")), "hex hashes are not keys");
});

// ---------------------------------------------------------------------------
// Runner
// ---------------------------------------------------------------------------

let passed = 0;
const failures = [];
tests.forEach((entry) => {
  try {
    entry.fn();
    passed += 1;
    console.log("ok   - " + entry.name);
  } catch (error) {
    failures.push({ name: entry.name, error });
    console.log("FAIL - " + entry.name);
    console.log("       " + (error && error.message ? error.message : String(error)));
  }
});

console.log("\n" + passed + "/" + tests.length + " tests passed");
if (failures.length > 0) {
  failures.forEach((failure) => {
    if (failure.error && failure.error.stack) {
      console.log("\n" + failure.name + "\n" + failure.error.stack);
    }
  });
  process.exit(1);
}
