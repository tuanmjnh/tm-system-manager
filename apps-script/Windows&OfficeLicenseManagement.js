const SHEET_NAME = "Danh_Sach_May";
const SS_URL =
  "https://docs.google.com/spreadsheets/d/1GsDhi-PbcJylNoSbZaXqtzF92ZCOe12LkASalCUdHQQ/edit";
const SCHEMA_VERSION = 2;

// Canonical column order for the schema v2 tabs. Row 1 of each tab must match.
const SCHEMA_V2 = {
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

// ---------------------------------------------------------------------------
// Setup helpers
// ---------------------------------------------------------------------------

// Creates/repairs the four schema v2 tabs. Header row 1 is rewritten in place,
// so running it twice never duplicates headers.
function setupSchemaV2() {
  const ss = SpreadsheetApp.openByUrl(SS_URL);
  const names = Object.keys(SCHEMA_V2);
  for (let i = 0; i < names.length; i++) {
    const name = names[i];
    const headers = SCHEMA_V2[name];
    let sheet = ss.getSheetByName(name);
    if (!sheet) {
      sheet = ss.insertSheet(name);
    }
    sheet.getRange(1, 1, 1, headers.length).setValues([headers]);
    sheet.setFrozenRows(1);
  }
  // Ensure the Summary control/dashboard tab exists without overwriting user edits.
  if (!ss.getSheetByName("Summary")) {
    const summary = ss.insertSheet("Summary");
    populateSummaryReport_(summary, false);
  }
  // Ensure the Vietnamese report tab Tong_Hop exists without overwriting user edits.
  if (!ss.getSheetByName("Tong_Hop")) {
    const tongHop = ss.insertSheet("Tong_Hop");
    populateSummaryReportVi_(tongHop);
  }
  Logger.log("Schema v2 tabs ready: " + names.join(", ") + ", Summary, Tong_Hop");
}

// Rebuilds the Summary dashboard formulas while preserving Summary!A1 (Kill Switch)
// and any saved Form URLs in B15/B16. Safe to run anytime from Apps Script editor.
function setupSummaryReport() {
  const ss = SpreadsheetApp.openByUrl(SS_URL);
  let summary = ss.getSheetByName("Summary");
  if (!summary) {
    summary = ss.insertSheet("Summary");
    populateSummaryReport_(summary, false);
  } else {
    populateSummaryReport_(summary, true);
  }
  // Also keep a Vietnamese mirror dashboard tab `Tong_Hop`.
  let tongHop = ss.getSheetByName("Tong_Hop");
  if (!tongHop) {
    tongHop = ss.insertSheet("Tong_Hop");
  }
  populateSummaryReportVi_(tongHop);
  Logger.log("Summary report dashboards ready: Summary, Tong_Hop");
}

function populateSummaryReportVi_(sheet) {
  const rows = [
    ["CHỈ SỐ TỔNG QUAN", "Số lượng", "", ""],
    ["Tổng số thiết bị (Devices)", "=MAX(COUNTA(Devices!A:A)-1,0)", "", ""],
    ["Tổng lượt quét (ScanHistory)", "=MAX(COUNTA(ScanHistory!A:A)-1,0)", "", ""],
    ["Tổng bản ghi bản quyền (Licenses)", "=MAX(COUNTA(Licenses!A:A)-1,0)", "", ""],
    ["Tổng sự kiện đồng bộ (SyncEvents)", "=MAX(COUNTA(SyncEvents!A:A)-1,0)", "", ""],
    ["Số máy đã cài Office", '=COUNTIF(Devices!S2:S,TRUE)+COUNTIF(Devices!S2:S,"Yes")', "", ""],
    ["Lần đồng bộ gần nhất", '=IFERROR(MAX(SyncEvents!C2:C),"")', "", ""],
    ["", "", "", ""],
    ["TRẠNG THÁI BẢN QUYỀN WINDOWS", "Số máy", "", ""],
    ["Đã kích hoạt (Licensed)", '=COUNTIF(Devices!P2:P,"*Licensed*")-COUNTIF(Devices!P2:P,"*Unlicensed*")', "", ""],
    ["Chưa kích hoạt (Unlicensed)", '=COUNTIF(Devices!P2:P,"*Unlicensed*")', "", ""],
    ["Dùng thử / Thông báo (Grace/Notification)", '=COUNTIF(Devices!P2:P,"*Grace*")+COUNTIF(Devices!P2:P,"*Notification*")', "", ""],
    ["Link chỉnh sửa Form", "=Summary!B15", "", ""],
    ["Link Form công khai", "=Summary!B16", "", ""],
    ["", "", "", ""],
    ["KÊNH BẢN QUYỀN WINDOWS", "Số máy", "", ""],
    ["OEM", '=COUNTIF(Devices!Q2:Q,"*OEM*")', "", ""],
    ["RETAIL", '=COUNTIF(Devices!Q2:Q,"*RETAIL*")', "", ""],
    ["VOLUME_MAK", '=COUNTIF(Devices!Q2:Q,"*MAK*")', "", ""],
    ["VOLUME_KMSCLIENT", '=COUNTIF(Devices!Q2:Q,"*KMS*")', "", ""],
    ["", "", "", ""],
    ["BẢN QUYỀN THEO NỀN TẢNG", "Tổng số", "Đã kích hoạt", ""],
    ["Windows", '=COUNTIF(Licenses!D2:D,"Windows")', '=COUNTIFS(Licenses!D2:D,"Windows",Licenses!J2:J,"*Licensed*")-COUNTIFS(Licenses!D2:D,"Windows",Licenses!J2:J,"*Unlicensed*")', ""],
    ["Office", '=COUNTIF(Licenses!D2:D,"Office")', '=COUNTIFS(Licenses!D2:D,"Office",Licenses!J2:J,"*Licensed*")-COUNTIFS(Licenses!D2:D,"Office",Licenses!J2:J,"*Unlicensed*")', ""],
    ["", "", "", ""],
    ["SỨC KHỎE ĐỒNG BỘ (SYNC EVENTS)", "Số lượt", "", ""],
    ["Thành công (accepted)", '=COUNTIF(SyncEvents!D2:D,"accepted")', "", ""],
    ["Trùng lặp (duplicate)", '=COUNTIF(SyncEvents!D2:D,"duplicate")', "", ""],
    ["Xung đột (conflict)", '=COUNTIF(SyncEvents!D2:D,"conflict")', "", ""],
    ["Từ chối (rejected)", '=COUNTIF(SyncEvents!D2:D,"rejected")', "", ""],
    ["Đang khóa (locked)", '=COUNTIF(SyncEvents!D2:D,"locked")', "", ""],
    ["Lỗi (error)", '=COUNTIF(SyncEvents!D2:D,"error")', "", ""],
    ["", "", "", ""],
    ["TOP PHIÊN BẢN WINDOWS", "", "TOP SẢN PHẨM OFFICE", ""],
    ['=IFERROR(QUERY(Devices!L2:L,"select L, count(L) where L is not null group by L order by count(L) desc limit 10 label L \'Phiên bản Windows\', count(L) \'Số máy\'",0),"")', "", '=IFERROR(QUERY(Devices!T2:T,"select T, count(T) where T is not null group by T order by count(T) desc limit 10 label T \'Sản phẩm Office\', count(T) \'Số máy\'",0),"")', ""],
  ];

  sheet.getRange(1, 1, rows.length, 4).setValues(rows);
  sheet.getRange(47, 1, 1, 4).setValues([["LỖI / XUNG ĐỘT ĐỒNG BỘ GẦN NHẤT (TOP 10)", "", "", ""]]);
  sheet
    .getRange(48, 1, 1, 1)
    .setValues([[
      '=IFERROR(QUERY(SyncEvents!A2:F,"select C, B, D, F where D <> \'accepted\' and D is not null order by C desc limit 10 label C \'Thời gian\', B \'Device_ID\', D \'Quyết định\', F \'Mã lỗi\'",0),"Không có lỗi")',
    ]]);
  sheet.setFrozenRows(1);
}

function populateSummaryReport_(summary, preserveExisting) {
  const existingSwitch = preserveExisting
    ? String(summary.getRange("A1").getValue() || "").trim()
    : "";
  const existingFormEdit = preserveExisting
    ? summary.getRange("B15").getValue()
    : "";
  const existingFormPublic = preserveExisting
    ? summary.getRange("B16").getValue()
    : "";

  const killSwitch = existingSwitch || "ON";
  const rows = [
    [killSwitch, "Kill Switch (ON/MO = accept sync, OFF/TAT = pause)", "", ""],
    ["", "", "", ""],
    ["OVERVIEW METRICS", "Count", "", ""],
    ["Total Devices", "=MAX(COUNTA(Devices!A:A)-1,0)", "", ""],
    ["Total Scans", "=MAX(COUNTA(ScanHistory!A:A)-1,0)", "", ""],
    ["Total License Records", "=MAX(COUNTA(Licenses!A:A)-1,0)", "", ""],
    ["Total Sync Events", "=MAX(COUNTA(SyncEvents!A:A)-1,0)", "", ""],
    ["Office Installed Devices", '=COUNTIF(Devices!S2:S,TRUE)+COUNTIF(Devices!S2:S,"Yes")', "", ""],
    ["Last Sync At", '=IFERROR(MAX(SyncEvents!C2:C),"")', "", ""],
    ["", "", "", ""],
    ["WINDOWS LICENSE STATUS", "Devices", "", ""],
    ["Licensed", '=COUNTIF(Devices!P2:P,"*Licensed*")-COUNTIF(Devices!P2:P,"*Unlicensed*")', "", ""],
    ["Unlicensed", '=COUNTIF(Devices!P2:P,"*Unlicensed*")', "", ""],
    ["Grace / Notification", '=COUNTIF(Devices!P2:P,"*Grace*")+COUNTIF(Devices!P2:P,"*Notification*")', "", ""],
    ["Form Edit URL", existingFormEdit, "", ""],
    ["Form Public URL", existingFormPublic, "", ""],
    ["", "", "", ""],
    ["WINDOWS LICENSE CHANNEL", "Devices", "", ""],
    ["OEM", '=COUNTIF(Devices!Q2:Q,"*OEM*")', "", ""],
    ["RETAIL", '=COUNTIF(Devices!Q2:Q,"*RETAIL*")', "", ""],
    ["VOLUME_MAK", '=COUNTIF(Devices!Q2:Q,"*MAK*")', "", ""],
    ["VOLUME_KMSCLIENT", '=COUNTIF(Devices!Q2:Q,"*KMS*")', "", ""],
    ["", "", "", ""],
    ["LICENSE RECORDS (BY PLATFORM)", "Total", "Licensed", ""],
    ["Windows", '=COUNTIF(Licenses!D2:D,"Windows")', '=COUNTIFS(Licenses!D2:D,"Windows",Licenses!J2:J,"*Licensed*")-COUNTIFS(Licenses!D2:D,"Windows",Licenses!J2:J,"*Unlicensed*")', ""],
    ["Office", '=COUNTIF(Licenses!D2:D,"Office")', '=COUNTIFS(Licenses!D2:D,"Office",Licenses!J2:J,"*Licensed*")-COUNTIFS(Licenses!D2:D,"Office",Licenses!J2:J,"*Unlicensed*")', ""],
    ["", "", "", ""],
    ["SYNC HEALTH (EVENTS)", "Count", "", ""],
    ["accepted", '=COUNTIF(SyncEvents!D2:D,"accepted")', "", ""],
    ["duplicate", '=COUNTIF(SyncEvents!D2:D,"duplicate")', "", ""],
    ["conflict", '=COUNTIF(SyncEvents!D2:D,"conflict")', "", ""],
    ["rejected", '=COUNTIF(SyncEvents!D2:D,"rejected")', "", ""],
    ["locked", '=COUNTIF(SyncEvents!D2:D,"locked")', "", ""],
    ["error", '=COUNTIF(SyncEvents!D2:D,"error")', "", ""],
    ["", "", "", ""],
    ["TOP WINDOWS EDITIONS", "", "TOP OFFICE PRODUCTS", ""],
    ['=IFERROR(QUERY(Devices!L2:L,"select L, count(L) where L is not null group by L order by count(L) desc limit 10 label L \'Edition\', count(L) \'Devices\'",0),"")', "", '=IFERROR(QUERY(Devices!T2:T,"select T, count(T) where T is not null group by T order by count(T) desc limit 10 label T \'Product\', count(T) \'Devices\'",0),"")', ""],
  ];

  summary.getRange(1, 1, rows.length, 4).setValues(rows);

  // Separate dynamic block below row 49 for recent non-accepted sync events.
  summary.getRange(49, 1, 1, 4).setValues([["RECENT SYNC ERRORS / CONFLICTS (TOP 10)", "", "", ""]]);
  summary
    .getRange(50, 1, 1, 1)
    .setValues([[
      '=IFERROR(QUERY(SyncEvents!A2:F,"select C, B, D, F where D <> \'accepted\' and D is not null order by C desc limit 10 label C \'Time\', B \'Device_ID\', D \'Decision\', F \'Error_Code\'",0),"No errors")',
    ]]);
  summary.setFrozenRows(1);
}

// name -> 0-based column index from row 1. Throws if a required header is absent.
function getHeaderMap_(sheet, requiredNames) {
  if (!sheet) {
    throw new Error("Missing sheet");
  }
  const lastColumn = Math.max(sheet.getLastColumn(), 1);
  const header = sheet.getRange(1, 1, 1, lastColumn).getValues()[0];
  const map = {};
  for (let i = 0; i < header.length; i++) {
    const name = String(
      header[i] === null || header[i] === undefined ? "" : header[i],
    ).trim();
    if (name && !Object.prototype.hasOwnProperty.call(map, name)) {
      map[name] = i;
    }
  }
  const required = requiredNames || [];
  for (let i = 0; i < required.length; i++) {
    if (!Object.prototype.hasOwnProperty.call(map, required[i])) {
      throw new Error("Missing header: " + required[i]);
    }
  }
  return map;
}

// Formula-injection guard: only strings are prefixed. Numbers/booleans untouched.
function sanitizeCell_(value) {
  if (value === null || value === undefined) {
    return "";
  }
  if (typeof value === "string" && /^[=+\-@]/.test(value)) {
    return "'" + value;
  }
  return value;
}

function getRequiredSheet_(ss, name) {
  const sheet = ss.getSheetByName(name);
  if (!sheet) {
    throw new Error("Missing sheet: " + name);
  }
  return sheet;
}

// Builds a full-width row array in the tab's own column order.
function buildRow_(map, fields) {
  let width = 0;
  const names = Object.keys(map);
  for (let i = 0; i < names.length; i++) {
    if (map[names[i]] + 1 > width) {
      width = map[names[i]] + 1;
    }
  }
  const row = [];
  for (let i = 0; i < width; i++) {
    row.push("");
  }
  const fieldNames = Object.keys(fields);
  for (let i = 0; i < fieldNames.length; i++) {
    const name = fieldNames[i];
    if (!Object.prototype.hasOwnProperty.call(map, name)) {
      continue;
    }
    row[map[name]] = sanitizeCell_(fields[name]);
  }
  return row;
}

function asObject_(value) {
  return value && typeof value === "object" ? value : {};
}

function asArray_(value) {
  return Array.isArray(value) ? value : [];
}

function text_(value) {
  return value === null || value === undefined ? "" : String(value);
}

function uniqueNonBlank_(values) {
  const out = [];
  for (let i = 0; i < values.length; i++) {
    const value = text_(values[i]).trim();
    if (value && out.indexOf(value) === -1) {
      out.push(value);
    }
  }
  return out;
}

function hardwareSummary_(windows) {
  const parts = [];
  const make = (
    text_(windows.Manufacturer).trim() +
    " " +
    text_(windows.Model).trim()
  ).trim();
  if (make) {
    parts.push(make);
  }
  const board = (
    text_(windows.BaseboardManufacturer).trim() +
    " " +
    text_(windows.BaseboardModel).trim()
  ).trim();
  if (board) {
    parts.push("Board: " + board);
  }
  const serial = text_(windows.BaseboardSerial).trim();
  if (serial) {
    parts.push("Serial: " + serial);
  }
  return parts.join(" | ");
}

function jsonOutput_(body) {
  return ContentService.createTextOutput(JSON.stringify(body)).setMimeType(
    ContentService.MimeType.JSON,
  );
}

// ---------------------------------------------------------------------------
// Form setup + form intake (kept from v1; form rows now go to ScanHistory)
// ---------------------------------------------------------------------------

// 1. CHẠY HÀM NÀY 1 LẦN ĐỂ TẠO GOOGLE FORM, ĐƯA VÀO FOLDER & LIÊN KẾT SHEETS
function setupFormAndTrigger() {
  const ss = SpreadsheetApp.openByUrl(SS_URL);

  const form = FormApp.create(
    "Nhập thông tin Bản quyền Máy tính (IT Inventory)",
  );

  form.addTextItem().setTitle("Tên máy tính (Ten_May)").setRequired(true);
  form.addTextItem().setTitle("UUID Mainboard");
  form.addTextItem().setTitle("Hãng & Model Mainboard");
  form.addTextItem().setTitle("Serial Mainboard");
  form.addTextItem().setTitle("Phiên bản Windows");
  form
    .addMultipleChoiceItem()
    .setTitle("Trạng thái Windows")
    .setChoiceValues(["Da kich hoat", "Chua kich hoat"]);
  form.addTextItem().setTitle("5 ký tự cuối Key Windows");
  form.addTextItem().setTitle("Phiên bản Office");
  form
    .addMultipleChoiceItem()
    .setTitle("Trạng thái Office")
    .setChoiceValues(["Da kich hoat", "Chua kich hoat"]);
  form.addTextItem().setTitle("5 ký tự cuối Key Office");
  form.addParagraphTextItem().setTitle("Ghi chú");

  // Tự động di chuyển Google Form vào cùng thư mục với Google Sheets
  const ssFile = DriveApp.getFileById(ss.getId());
  const parents = ssFile.getParents();
  if (parents.hasNext()) {
    const targetFolder = parents.next();
    const formFile = DriveApp.getFileById(form.getId());
    formFile.moveTo(targetFolder);
  }

  // Save Form URLs to B15/B16 of the Summary tab (falls back to legacy Thong_Ke).
  const statSheet =
    ss.getSheetByName("Summary") || ss.getSheetByName("Thong_Ke");
  if (statSheet) {
    statSheet.getRange("A15").setValue("Link điền Google Form:");
    statSheet.getRange("B15").setValue(form.getPublishedUrl());
    statSheet.getRange("A16").setValue("Link chỉnh sửa Form:");
    statSheet.getRange("B16").setValue(form.getEditUrl());
  }

  // Xóa các trigger cũ (nếu có) để tránh nhân đôi dữ liệu rồi tạo Trigger mới
  const triggers = ScriptApp.getProjectTriggers();
  triggers.forEach((t) => {
    if (t.getHandlerFunction() === "onFormSubmitHandler") {
      ScriptApp.deleteTrigger(t);
    }
  });

  ScriptApp.newTrigger("onFormSubmitHandler")
    .forForm(form)
    .onFormSubmit()
    .create();

  Logger.log("HOÀN TẤT! File Form đã được đưa vào thư mục.");
  Logger.log("Link điền Form (dán vào file .bat): " + form.getPublishedUrl());
}

// 2. FORM SUBMISSIONS ARE UNRESOLVED SCANS: history only, never Devices.
function onFormSubmitHandler(e) {
  const lock = LockService.getScriptLock();
  let acquired = false;
  try {
    try {
      lock.waitLock(30000);
      acquired = true;
    } catch (lockError) {
      Logger.log("Form sync skipped: could not acquire the script lock.");
      return;
    }

    const ss = SpreadsheetApp.openByUrl(SS_URL);
    const sheet = getRequiredSheet_(ss, "ScanHistory");
    const map = getHeaderMap_(sheet, SCHEMA_V2.ScanHistory);

    const responses = e.response.getItemResponses();
    const ans = {};
    responses.forEach((r) => (ans[r.getItem().getTitle()] = r.getResponse()));

    const officeVersion = text_(ans["Phiên bản Office"]).trim();
    const officeStatus = text_(ans["Trạng thái Office"]).trim();
    const officeKey = text_(ans["5 ký tự cuối Key Office"]).trim();
    const officeSummary = uniqueNonBlank_([officeVersion, officeStatus]).join(
      ", ",
    );
    const hardwareParts = [];
    const uuid = text_(ans["UUID Mainboard"]).trim();
    const boardModel = text_(ans["Hãng & Model Mainboard"]).trim();
    const boardSerial = text_(ans["Serial Mainboard"]).trim();
    if (uuid) {
      hardwareParts.push("UUID: " + uuid);
    }
    if (boardModel) {
      hardwareParts.push("Board: " + boardModel);
    }
    if (boardSerial) {
      hardwareParts.push("Serial: " + boardSerial);
    }

    sheet.appendRow(
      buildRow_(map, {
        Scan_ID: Utilities.getUuid(),
        Device_ID: "UNRESOLVED:FORM",
        Scanned_At: new Date().toISOString(),
        Computer_Name: ans["Tên máy tính (Ten_May)"] || "",
        Windows_License_Status: ans["Trạng thái Windows"] || "",
        Windows_Partial_Key: ans["5 ký tự cuối Key Windows"] || "",
        Office_License_Count:
          officeVersion || officeStatus || officeKey ? 1 : 0,
        Office_License_Summary: officeSummary,
        Hardware_Summary: hardwareParts.join(" | "),
        Sync_Status: "unresolved",
        Client_Version: "GoogleForm",
        Schema_Version: SCHEMA_VERSION,
      }),
    );
    SpreadsheetApp.flush();
  } finally {
    if (acquired) {
      lock.releaseLock();
    }
  }
}

// ---------------------------------------------------------------------------
// Schema v2 writers
// ---------------------------------------------------------------------------

// Returns { action, row }. action: 'inserted' | 'updated' | 'conflict'.
function upsertDevice_(ss, payload) {
  const device = asObject_(payload.device);
  const scan = asObject_(payload.scan);
  const inventory = asObject_(payload.inventory);
  const windows = asObject_(inventory.windows);
  const office = asArray_(inventory.officeLicenses);

  const deviceId = text_(device.deviceId).trim();
  const scannedAt = text_(scan.scannedAt);
  const sheet = getRequiredSheet_(ss, "Devices");
  const map = getHeaderMap_(sheet, SCHEMA_V2.Devices);

  const deviceColumn = map["Device_ID"];
  const lastRow = sheet.getLastRow();
  const deviceRows = [];
  if (lastRow > 1) {
    const ids = sheet.getRange(2, deviceColumn + 1, lastRow - 1, 1).getValues();
    for (let i = 0; i < ids.length; i++) {
      if (text_(ids[i][0]).trim() === deviceId) {
        deviceRows.push(i + 2);
      }
    }
  }

  if (deviceRows.length > 1) {
    // Duplicate identities: write nothing, keep the audit trail in ScanHistory.
    return { action: "conflict", row: "", previous: null, width: 0 };
  }

  const productNames = uniqueNonBlank_(
    office.map(function (record) {
      return asObject_(record).OfficeProductName;
    }),
  );
  const licenseNames = uniqueNonBlank_(
    office.map(function (record) {
      return asObject_(record).OfficeLicenseName;
    }),
  );

  const fields = {
    Device_ID: deviceId,
    Computer_Name: text_(device.computerName).trim(),
    Domain: windows.Domain,
    Manufacturer: windows.Manufacturer,
    Computer_Model: windows.Model,
    System_UUID: windows.SystemUuid,
    Baseboard_Manufacturer: windows.BaseboardManufacturer,
    Baseboard_Model: windows.BaseboardModel,
    Baseboard_Serial: windows.BaseboardSerial,
    Windows_Product_Name: windows.ProductName,
    Windows_Version: windows.Version,
    Windows_Build: windows.Build,
    Windows_Architecture: windows.Architecture,
    Windows_License_Status: windows.LicenseStatusText,
    Windows_License_Channel: windows.LicenseChannel,
    Windows_Partial_Key: windows.PartialProductKey,
    Office_Installed: office.length > 0 ? "Yes" : "No",
    Office_Product_Summary: productNames.join(", "),
    Office_License_Summary: licenseNames.join(", "),
    Inventory_Source: "TM-WinCare",
    Last_Scan_ID: text_(scan.scanId).trim(),
    Schema_Version: SCHEMA_VERSION,
  };

  if (deviceRows.length === 0) {
    fields.First_Seen_At = scannedAt;
    fields.Last_Seen_At = scannedAt;
    fields.Notes = "";
    const inserted = buildRow_(map, fields);
    sheet.appendRow(inserted);
    return {
      action: "inserted",
      row: sheet.getLastRow(),
      previous: null,
      width: inserted.length,
    };
  }

  // Update in place: First_Seen_At and Notes are re-read and written back as-is.
  const rowNumber = deviceRows[0];
  const width = Math.max(sheet.getLastColumn(), 1);
  const existing = sheet.getRange(rowNumber, 1, 1, width).getValues()[0];
  fields.First_Seen_At = existing[map["First_Seen_At"]];
  fields.Last_Seen_At = scannedAt;
  fields.Notes = existing[map["Notes"]];
  const row = buildRow_(map, fields);
  sheet.getRange(rowNumber, 1, 1, row.length).setValues([row]);
  // `previous` lets doPost put the old row back when a later write fails.
  return {
    action: "updated",
    row: rowNumber,
    previous: existing,
    width: row.length,
  };
}

// Appends one ScanHistory row. Always called, including for conflicts.
function appendScanHistory_(ss, payload, deviceAction, deviceRow) {
  const device = asObject_(payload.device);
  const scan = asObject_(payload.scan);
  const inventory = asObject_(payload.inventory);
  const windows = asObject_(inventory.windows);
  const office = asArray_(inventory.officeLicenses);
  const sheet = getRequiredSheet_(ss, "ScanHistory");
  const map = getHeaderMap_(sheet, SCHEMA_V2.ScanHistory);

  sheet.appendRow(
    buildRow_(map, {
      Scan_ID: text_(scan.scanId).trim(),
      Device_ID: text_(device.deviceId).trim(),
      Scanned_At: text_(scan.scannedAt),
      Computer_Name: text_(device.computerName).trim(),
      Windows_License_Status: windows.LicenseStatusText,
      Windows_Partial_Key: windows.PartialProductKey,
      Office_License_Count: office.length,
      Office_License_Summary: uniqueNonBlank_(
        office.map(function (record) {
          return asObject_(record).OfficeLicenseName;
        }),
      ).join(", "),
      Hardware_Summary: hardwareSummary_(windows),
      Sync_Status: deviceAction === "conflict" ? "conflict" : "applied",
      Client_Version: text_(payload.clientVersion),
      Schema_Version: SCHEMA_VERSION,
    }),
  );
  return sheet.getLastRow();
}

// One row per Windows key candidate, then one per Office license record.
// `Licenses` is a per-scan history tab: License_Record_ID carries the scanId, so
// a rescan with a new Scan_ID adds rows and a retry of the same scan adds none.
function buildLicenseRows_(map, payload) {
  const device = asObject_(payload.device);
  const scan = asObject_(payload.scan);
  const inventory = asObject_(payload.inventory);
  const windows = asObject_(inventory.windows);
  const office = asArray_(inventory.officeLicenses);
  const options = asObject_(payload.options);

  const scanId = text_(scan.scanId).trim();
  const deviceId = text_(device.deviceId).trim();
  const scannedAt = text_(scan.scannedAt);
  const consent = options.includeFullKeys === true;
  const rows = [];

  const windowsKeys = asArray_(windows.Keys);
  for (let i = 0; i < windowsKeys.length; i++) {
    const candidate = asObject_(windowsKeys[i]);
    rows.push(
      buildRow_(map, {
        License_Record_ID: scanId + ":windows:" + (i + 1),
        Scan_ID: scanId,
        Device_ID: deviceId,
        Platform: "Windows",
        Product_Name: candidate.ProductName,
        License_Name: windows.LicenseName,
        License_Description: candidate.Description,
        License_Status: candidate.LicenseStatus,
        Error_Code: "",
        Partial_Product_Key: candidate.PartialProductKey,
        Full_Key_Available: candidate.FullKeyAvailable === true,
        Full_Key_Source: candidate.KeySource,
        Full_Key_Match_Status: candidate.MatchConfidence,
        Key_Export_Consent: consent,
        Detected_At: scannedAt,
      }),
    );
  }

  for (let i = 0; i < office.length; i++) {
    const record = asObject_(office[i]);
    rows.push(
      buildRow_(map, {
        License_Record_ID: scanId + ":office:" + (i + 1),
        Scan_ID: scanId,
        Device_ID: deviceId,
        Platform: "Office",
        Product_Name: record.OfficeProductName,
        Product_ID: record.OfficeProductId,
        SKU_ID: record.OfficeSkuId,
        License_Name: record.OfficeLicenseName,
        License_Description: record.OfficeLicenseDescription,
        License_Status: record.OfficeLicenseStatus,
        Error_Code: record.OfficeErrorCode,
        Partial_Product_Key: record.OfficePartialProductKey,
        Full_Key_Available: text_(record.FullKeyCandidate) !== "",
        Full_Key_Source: record.FullKeySource,
        Full_Key_Match_Status: record.FullKeyMatchStatus,
        Key_Export_Consent: consent,
        Detected_At: scannedAt,
      }),
    );
  }

  return rows;
}

function appendLicenses_(ss, payload) {
  const sheet = getRequiredSheet_(ss, "Licenses");
  const map = getHeaderMap_(sheet, SCHEMA_V2.Licenses);
  const rows = buildLicenseRows_(map, payload);
  const startRow = sheet.getLastRow() + 1;
  if (rows.length > 0) {
    sheet.getRange(startRow, 1, rows.length, rows[0].length).setValues(rows);
  }
  return { startRow: rows.length > 0 ? startRow : 0, count: rows.length };
}

function appendSyncEvent_(ss, payload, decision, rowRef) {
  const device = asObject_(payload.device);
  const sheet = getRequiredSheet_(ss, "SyncEvents");
  const map = getHeaderMap_(sheet, SCHEMA_V2.SyncEvents);
  sheet.appendRow(
    buildRow_(map, {
      Request_ID: text_(payload.requestId),
      Device_ID: text_(device.deviceId).trim(),
      Received_At: new Date().toISOString(),
      Decision: decision,
      Row_Ref: rowRef,
      Error_Code: "",
      Schema_Version: SCHEMA_VERSION,
    }),
  );
  return sheet.getLastRow();
}

// ---------------------------------------------------------------------------
// POST retry safety (idempotency by scanId, repair, rollback)
// ---------------------------------------------------------------------------

// Finds the ScanHistory row for a Scan_ID. The endpoint validates the tabs
// before this runs, so a missing tab throws a clear "Missing header" error.
function findScanRecord_(ss, scanId) {
  const record = { found: false, historyRow: 0, deviceId: "", syncStatus: "" };
  const sheet = getRequiredSheet_(ss, "ScanHistory");
  const map = getHeaderMap_(sheet, SCHEMA_V2.ScanHistory);
  const lastRow = sheet.getLastRow();
  if (lastRow <= 1) return record;
  // Read the Scan_ID column only; fetch one full row after a match.
  const ids = sheet.getRange(2, map["Scan_ID"] + 1, lastRow - 1, 1).getValues();
  for (let i = 0; i < ids.length; i++) {
    if (text_(ids[i][0]).trim() !== scanId) continue;
    record.found = true;
    record.historyRow = i + 2;
    const width = Math.max(sheet.getLastColumn(), 1);
    const row = sheet.getRange(record.historyRow, 1, 1, width).getValues()[0];
    record.deviceId = text_(row[map["Device_ID"]]).trim();
    record.syncStatus = text_(row[map["Sync_Status"]]).trim();
    return record;
  }
  return record;
}

function findDeviceRow_(ss, deviceId) {
  const sheet = getRequiredSheet_(ss, "Devices");
  const map = getHeaderMap_(sheet, SCHEMA_V2.Devices);
  const lastRow = sheet.getLastRow();
  if (lastRow <= 1) return 0;
  const ids = sheet
    .getRange(2, map["Device_ID"] + 1, lastRow - 1, 1)
    .getValues();
  for (let i = 0; i < ids.length; i++) {
    if (text_(ids[i][0]).trim() === deviceId) return i + 2;
  }
  return 0;
}

// A retry of a recorded scan writes nothing twice. Only licence rows that are
// truly missing are added back, so a crash between the history write and the
// licence write heals on the retry. Returns the number of rows added.
function repairRecordedScan_(ss, payload) {
  const sheet = getRequiredSheet_(ss, "Licenses");
  const map = getHeaderMap_(sheet, SCHEMA_V2.Licenses);
  const rows = buildLicenseRows_(map, payload);
  const present = {};
  const lastRow = sheet.getLastRow();
  if (lastRow > 1) {
    const ids = sheet
      .getRange(2, map["License_Record_ID"] + 1, lastRow - 1, 1)
      .getValues();
    for (let i = 0; i < ids.length; i++) {
      const id = text_(ids[i][0]).trim();
      if (id) present[id] = true;
    }
  }
  const missing = rows.filter(function (row) {
    return !present[text_(row[map["License_Record_ID"]]).trim()];
  });
  if (missing.length > 0) {
    sheet
      .getRange(sheet.getLastRow() + 1, 1, missing.length, missing[0].length)
      .setValues(missing);
  }
  return missing.length;
}

// Clears every row this request wrote, and puts the previous Devices row back.
function rollbackPostWrite_(ss, write) {
  const cleared = [];
  const failed = [];
  function clearRow(tab, row, count) {
    if (!row) return;
    try {
      const sheet = getRequiredSheet_(ss, tab);
      sheet.getRange(row, 1, count, sheet.getLastColumn()).clearContent();
      cleared.push(tab);
    } catch (err) {
      failed.push(tab);
    }
  }

  clearRow("SyncEvents", write.eventRow, 1);
  if (write.licenseStartRow && write.licenseCount > 0) {
    try {
      const licenses = getRequiredSheet_(ss, "Licenses");
      licenses
        .getRange(
          write.licenseStartRow,
          1,
          write.licenseCount,
          licenses.getLastColumn(),
        )
        .clearContent();
      cleared.push("Licenses");
    } catch (err) {
      failed.push("Licenses");
    }
  }
  clearRow("ScanHistory", write.historyRow, 1);
  if (write.device) {
    try {
      const devices = getRequiredSheet_(ss, "Devices");
      if (write.device.action === "inserted") {
        devices
          .getRange(
            write.device.row,
            1,
            1,
            write.device.width || SCHEMA_V2.Devices.length,
          )
          .clearContent();
        cleared.push("Devices");
      } else if (
        write.device.action === "updated" &&
        write.device.previous &&
        write.device.previous.length > 0
      ) {
        devices
          .getRange(write.device.row, 1, 1, write.device.previous.length)
          .setValues([write.device.previous]);
        cleared.push("Devices");
      }
    } catch (err) {
      failed.push("Devices");
    }
  }
  try {
    SpreadsheetApp.flush();
  } catch (err) {
    failed.push("flush");
  }
  return { cleared: cleared, failed: failed };
}

// Kill switch: Summary!A1 (or legacy Thong_Ke!A1) (MO/ON) wins when it has a
// value; otherwise script property TM_KILL_SWITCH is used; otherwise closed.
function readKillSwitch_(ss) {
  const summarySheet = ss.getSheetByName("Summary");
  const statSheet = summarySheet || ss.getSheetByName("Thong_Ke");
  const sheetLabel = summarySheet ? "Summary" : "Thong_Ke";
  const cell = statSheet
    ? String(statSheet.getRange("A1").getValue()).trim().toUpperCase()
    : "";
  if (cell !== "") {
    return { on: cell === "MO" || cell === "ON", source: sheetLabel + "!A1" };
  }
  const property = String(
    PropertiesService.getScriptProperties().getProperty("TM_KILL_SWITCH") || "",
  )
    .trim()
    .toUpperCase();
  if (property !== "") {
    return {
      on: property === "MO" || property === "ON",
      source: "TM_KILL_SWITCH",
    };
  }
  return { on: false, source: "unconfigured" };
}

// Brute-force guard: Apps Script does not expose the caller IP, so the lockout
// is global. Five wrong PINs within ten minutes close the endpoint for ten
// minutes; a correct PIN clears the counters.
const PIN_FAILURE_LIMIT = 5;
const PIN_FAILURE_WINDOW_MS = 10 * 60 * 1000;
const PIN_LOCKOUT_MS = 10 * 60 * 1000;

function pinLockRemainingMs_(now) {
  const until = Number(
    PropertiesService.getScriptProperties().getProperty(
      "TM_PIN_LOCKED_UNTIL",
    ) || 0,
  );
  return until > now ? until - now : 0;
}

function recordPinFailure_(now) {
  const props = PropertiesService.getScriptProperties();
  const windowStart = Number(props.getProperty("TM_PIN_WINDOW_START") || 0);
  let count = Number(props.getProperty("TM_PIN_FAILURES") || 0);
  if (!windowStart || now - windowStart > PIN_FAILURE_WINDOW_MS) {
    count = 0;
    props.setProperty("TM_PIN_WINDOW_START", String(now));
  }
  count += 1;
  if (count >= PIN_FAILURE_LIMIT) {
    props.setProperty("TM_PIN_LOCKED_UNTIL", String(now + PIN_LOCKOUT_MS));
    props.setProperty("TM_PIN_FAILURES", "0");
    props.setProperty("TM_PIN_WINDOW_START", "0");
    return;
  }
  props.setProperty("TM_PIN_FAILURES", String(count));
}

function clearPinFailures_() {
  const props = PropertiesService.getScriptProperties();
  props.setProperty("TM_PIN_FAILURES", "0");
  props.setProperty("TM_PIN_WINDOW_START", "0");
  props.setProperty("TM_PIN_LOCKED_UNTIL", "0");
}

// ---------------------------------------------------------------------------
// Legacy "Danh_Sach_May" -> schema v2 migration (dry-run first)
// ---------------------------------------------------------------------------

// Header aliases actually used by the unversioned legacy tab. First match wins.
const LEGACY_ALIASES = {
  computerName: [
    "Ten_May",
    "Tên máy tính (Ten_May)",
    "Tên máy tính",
    "Computer_Name",
  ],
  uuid: ["UUID_Mainboard", "UUID Mainboard", "System_UUID", "UUID"],
  boardModel: ["Model_Mainboard", "Hãng & Model Mainboard", "Computer_Model"],
  boardSerial: ["Serial_Mainboard", "Serial Mainboard", "Baseboard_Serial"],
  windowsVersion: ["Phien_Ban_Win", "Phiên bản Windows", "Windows_Version"],
  windowsStatus: [
    "Trang_Thai_Win",
    "Trạng thái Windows",
    "Windows_License_Status",
  ],
  windowsPartialKey: [
    "Key_Win_5_Cuoi",
    "5 ký tự cuối Key Windows",
    "Windows_Partial_Key",
  ],
  officeVersion: ["Phien_Ban_Office", "Phiên bản Office", "Office_Version"],
  officeStatus: ["Trang_Thai_Office", "Trạng thái Office"],
  notes: ["Ghi_Chu", "Ghi chú", "Notes"],
  timestamp: ["Thoi_Gian_Check", "Thời gian check", "Timestamp"],
};

const LEGACY_CONCEPTS = {
  computerName: "computer name",
  uuid: "system UUID",
  boardModel: "board model",
  boardSerial: "board serial",
  windowsVersion: "Windows version",
  windowsStatus: "Windows licence status",
  windowsPartialKey: "Windows partial key",
  officeVersion: "Office version",
  officeStatus: "Office licence status",
  notes: "notes",
  timestamp: "scan timestamp",
};

function findAliasColumn_(map, aliases) {
  for (let i = 0; i < aliases.length; i++) {
    if (Object.prototype.hasOwnProperty.call(map, aliases[i])) {
      return map[aliases[i]];
    }
  }
  return -1;
}

function isBlankText_(value) {
  return text_(value).trim() === "";
}

// The legacy "5 char" column is misnamed: its producer writes
// "Active: <full key> | Backup: <full key> | OEM-BIOS: <full key>".
// Reduce to the last five characters so a full key never reaches a v2 cell.
function partialKeyFromLegacy_(raw) {
  const segment = text_(raw).split("|")[0];
  const marker = segment.indexOf(": ");
  const candidate = (
    marker === -1 ? segment : segment.slice(marker + 2)
  ).trim();
  if (!candidate || /^N\/A$/i.test(candidate)) {
    return { value: "", reduced: true };
  }
  if (/^[A-Za-z0-9]{5}$/.test(candidate)) {
    return { value: candidate.toUpperCase(), reduced: true };
  }
  if (/^([A-Za-z0-9]{5}-){4}[A-Za-z0-9]{5}$/.test(candidate)) {
    return { value: candidate.slice(-5).toUpperCase(), reduced: true };
  }
  if (/^[A-Za-z0-9]{25}$/.test(candidate)) {
    return { value: candidate.slice(-5).toUpperCase(), reduced: true };
  }
  return { value: "", reduced: false };
}

// Mirrors Test-PlaceholderIdentifier in LicenseModel.ps1.
function isPlaceholderIdentifier_(value) {
  const normalized = text_(value).trim().toUpperCase();
  if (!normalized) {
    return true;
  }
  const placeholders = [
    "N/A",
    "NA",
    "UNKNOWN",
    "NONE",
    "DEFAULT STRING",
    "TO BE FILLED BY O.E.M.",
  ];
  if (placeholders.indexOf(normalized) !== -1) {
    return true;
  }
  const hex = normalized.replace(/-/g, "");
  if (/^0+$/.test(hex) && normalized.replace(/[0-9A-F-]/g, "") === "") {
    return true;
  }
  return false;
}

// Returns the .NET "D" form (lowercase, hyphenated) or "" when not a UUID.
function canonicalUuid_(value) {
  if (isPlaceholderIdentifier_(value)) {
    return "";
  }
  const compact = text_(value).trim().replace(/^\{/, "").replace(/\}$/, "");
  if (
    !/^[0-9a-fA-F]{8}-?[0-9a-fA-F]{4}-?[0-9a-fA-F]{4}-?[0-9a-fA-F]{4}-?[0-9a-fA-F]{12}$/.test(
      compact,
    )
  ) {
    return "";
  }
  const hex = compact.replace(/-/g, "").toLowerCase();
  if (/^0+$/.test(hex)) {
    return "";
  }
  return (
    hex.slice(0, 8) +
    "-" +
    hex.slice(8, 12) +
    "-" +
    hex.slice(12, 16) +
    "-" +
    hex.slice(16, 20) +
    "-" +
    hex.slice(20)
  );
}

function sha256Hex_(value) {
  const bytes = Utilities.computeDigest(
    Utilities.DigestAlgorithm.SHA_256,
    value,
  );
  let hex = "";
  for (let i = 0; i < bytes.length; i++) {
    const byte = bytes[i] < 0 ? bytes[i] + 256 : bytes[i];
    hex += (byte < 16 ? "0" : "") + byte.toString(16);
  }
  return hex;
}

// Migration-only ladder: UUID, then HW (legacy serial|model, no manufacturer),
// then nothing (the caller falls back to LEGACY:<row> and skips the row).
function legacyDeviceId_(uuid, serial, model) {
  const canonical = canonicalUuid_(uuid);
  if (canonical) {
    return "UUID:" + canonical;
  }
  if (!isPlaceholderIdentifier_(serial)) {
    const fingerprint =
      text_(serial).trim().toLowerCase() +
      "|" +
      text_(model).trim().toLowerCase();
    return "HW:" + sha256Hex_(fingerprint);
  }
  return "";
}

function looksLikeDateValue_(value) {
  if (Object.prototype.toString.call(value) === "[object Date]") {
    return true;
  }
  const raw = text_(value).trim();
  if (!raw) {
    return false;
  }
  return (
    /^\d{4}-\d{1,2}-\d{1,2}/.test(raw) || /^\d{1,2}\/\d{1,2}\/\d{4}/.test(raw)
  );
}

function legacyCell_(row, column) {
  if (column === undefined || column < 0 || column >= row.length) {
    return "";
  }
  return text_(row[column]).trim();
}

function legacyCellRaw_(row, column) {
  if (column === undefined || column < 0 || column >= row.length) {
    return "";
  }
  const value = row[column];
  return value instanceof Date ? value.toISOString() : text_(value).trim();
}

function legacyRowFields_(row, columns) {
  return {
    computerName: legacyCell_(row, columns.computerName),
    uuid: legacyCell_(row, columns.uuid),
    boardModel: legacyCell_(row, columns.boardModel),
    boardSerial: legacyCell_(row, columns.boardSerial),
    windowsVersion: legacyCell_(row, columns.windowsVersion),
    windowsStatus: legacyCell_(row, columns.windowsStatus),
    windowsPartialKey: legacyCell_(row, columns.windowsPartialKey),
    officeVersion: legacyCell_(row, columns.officeVersion),
    officeStatus: legacyCell_(row, columns.officeStatus),
    notes: legacyCell_(row, columns.notes),
    timestamp: legacyCellRaw_(row, columns.timestamp),
  };
}

function allLegacyFieldsBlank_(fields) {
  const names = Object.keys(fields);
  for (let i = 0; i < names.length; i++) {
    if (!isBlankText_(fields[names[i]])) {
      return false;
    }
  }
  return true;
}

function isBlankMarker_(value) {
  const raw = text_(value).trim();
  return !raw || /^(n\/a|na|none|unknown|-)$/i.test(raw);
}

function legacyOfficeInstalled_(version, status) {
  if (isBlankMarker_(version) && isBlankMarker_(status)) {
    return "No";
  }
  const combined = (text_(version) + " " + text_(status)).toLowerCase();
  if (
    combined.indexOf("chua cai") !== -1 ||
    combined.indexOf("chưa cài") !== -1 ||
    combined.indexOf("not installed") !== -1
  ) {
    return "No";
  }
  return "Yes";
}

function legacyHardwareSummary_(model, serial) {
  const parts = [];
  const board = text_(model).trim();
  const boardSerial = text_(serial).trim();
  if (board) {
    parts.push("Board: " + board);
  }
  if (boardSerial) {
    parts.push("Serial: " + boardSerial);
  }
  return parts.join(" | ");
}

function legacyDeviceFields_(fields, deviceId, scanId) {
  return {
    Device_ID: deviceId,
    First_Seen_At: fields.timestamp,
    Last_Seen_At: fields.timestamp,
    Computer_Name: fields.computerName,
    System_UUID: canonicalUuid_(fields.uuid),
    Baseboard_Model: fields.boardModel,
    Windows_Version: fields.windowsVersion,
    Windows_License_Status: fields.windowsStatus,
    Windows_Partial_Key: fields.windowsPartialKey,
    Office_Installed: legacyOfficeInstalled_(
      fields.officeVersion,
      fields.officeStatus,
    ),
    Office_Product_Summary: fields.officeVersion,
    Inventory_Source: "Legacy import",
    Last_Scan_ID: scanId,
    Notes: fields.notes,
    Schema_Version: SCHEMA_VERSION,
  };
}

function legacyHistoryFields_(fields, deviceId, scanId) {
  return {
    Scan_ID: scanId,
    Device_ID: deviceId,
    Scanned_At: fields.timestamp,
    Computer_Name: fields.computerName,
    Windows_License_Status: fields.windowsStatus,
    Windows_Partial_Key: fields.windowsPartialKey,
    Office_License_Count: 0,
    Office_License_Summary: fields.officeVersion,
    Hardware_Summary: legacyHardwareSummary_(
      fields.boardModel,
      fields.boardSerial,
    ),
    Sync_Status: "migrated",
    Client_Version: "legacy",
    Schema_Version: SCHEMA_VERSION,
  };
}

// One-time backfill. dryRun defaults to true; pass false explicitly to write.
function migrateLegacyRows(dryRun) {
  const dry = dryRun !== false;
  const report = {
    dryRun: dry,
    scanned: 0,
    mapped: 0,
    skipped: 0,
    written: 0,
    duplicateDeviceIds: [],
    conflicts: [],
  };
  function finish() {
    Logger.log(
      "Legacy migration dryRun=" +
        dry +
        ": scanned=" +
        report.scanned +
        ", mapped=" +
        report.mapped +
        ", skipped=" +
        report.skipped +
        ", written=" +
        report.written +
        ", duplicates=" +
        report.duplicateDeviceIds.length +
        ", conflicts=" +
        report.conflicts.length,
    );
    return report;
  }

  const ss = SpreadsheetApp.openByUrl(SS_URL);
  const legacy = ss.getSheetByName(SHEET_NAME);
  if (!legacy) {
    report.conflicts.push(
      'Tab "' + SHEET_NAME + '" is missing; nothing to migrate.',
    );
    return finish();
  }

  // Read-only: one data read, plus the header row through getHeaderMap_.
  const values = legacy.getDataRange().getValues();
  const legacyMap = getHeaderMap_(legacy);
  if (values.length < 2) {
    return finish();
  }

  const columns = {};
  const missing = [];
  const conceptNames = Object.keys(LEGACY_ALIASES);
  for (let i = 0; i < conceptNames.length; i++) {
    const concept = conceptNames[i];
    const column = findAliasColumn_(legacyMap, LEGACY_ALIASES[concept]);
    columns[concept] = column;
    if (column < 0) {
      missing.push(concept);
    }
  }
  // Fallback for the legacy timestamp: the first column, when it holds dates.
  if (columns.timestamp < 0) {
    for (let r = 1; r < values.length; r++) {
      if (looksLikeDateValue_(values[r].length ? values[r][0] : "")) {
        columns.timestamp = 0;
        missing.splice(missing.indexOf("timestamp"), 1);
        break;
      }
    }
  }
  for (let i = 0; i < missing.length; i++) {
    const concept = missing[i];
    report.conflicts.push(
      'Missing legacy column for "' +
        LEGACY_CONCEPTS[concept] +
        '"; tried: ' +
        LEGACY_ALIASES[concept].join(", ") +
        ". Field left blank for every row.",
    );
  }

  const devicesSheet = ss.getSheetByName("Devices");
  const historySheet = ss.getSheetByName("ScanHistory");
  if (!devicesSheet || !historySheet) {
    report.conflicts.push(
      "Devices and ScanHistory tabs are required; run setupSchemaV2 first. Nothing was migrated.",
    );
    return finish();
  }
  let devicesMap;
  let historyMap;
  try {
    devicesMap = getHeaderMap_(devicesSheet, SCHEMA_V2.Devices);
    historyMap = getHeaderMap_(historySheet, SCHEMA_V2.ScanHistory);
  } catch (err) {
    report.conflicts.push(
      "Cannot migrate: " +
        (err && err.message ? String(err.message) : String(err)) +
        ". Run setupSchemaV2 first; nothing was migrated.",
    );
    return finish();
  }

  const existingDeviceIds = {};
  const deviceLastRow = devicesSheet.getLastRow();
  if (deviceLastRow > 1) {
    const ids = devicesSheet
      .getRange(2, devicesMap["Device_ID"] + 1, deviceLastRow - 1, 1)
      .getValues();
    for (let i = 0; i < ids.length; i++) {
      const id = text_(ids[i][0]).trim();
      if (id) {
        existingDeviceIds[id] = true;
      }
    }
  }
  const existingScanIds = {};
  const historyLastRow = historySheet.getLastRow();
  if (historyLastRow > 1) {
    const ids = historySheet
      .getRange(2, historyMap["Scan_ID"] + 1, historyLastRow - 1, 1)
      .getValues();
    for (let i = 0; i < ids.length; i++) {
      const id = text_(ids[i][0]).trim();
      if (id) {
        existingScanIds[id] = true;
      }
    }
  }

  const idsByRow = {};
  const accepted = [];
  for (let r = 1; r < values.length; r++) {
    const rowNumber = r + 1;
    const row = values[r] || [];
    report.scanned += 1;
    const fields = legacyRowFields_(row, columns);
    if (allLegacyFieldsBlank_(fields)) {
      report.skipped += 1;
      continue;
    }

    const partial = partialKeyFromLegacy_(fields.windowsPartialKey);
    fields.windowsPartialKey = partial.value;
    if (!partial.reduced) {
      report.conflicts.push(
        "Row " +
          rowNumber +
          ": Windows partial key could not be reduced to 5 characters; left blank.",
      );
    }

    let deviceId = legacyDeviceId_(
      fields.uuid,
      fields.boardSerial,
      fields.boardModel,
    );
    if (!deviceId) {
      deviceId = "LEGACY:" + rowNumber;
      if (!Object.prototype.hasOwnProperty.call(idsByRow, deviceId)) {
        idsByRow[deviceId] = [rowNumber];
      }
      report.skipped += 1;
      report.conflicts.push(
        "Row " +
          rowNumber +
          " unresolved: no valid UUID or board serial, so Device_ID " +
          deviceId +
          " was not migrated.",
      );
      continue;
    }

    if (deviceId.indexOf("HW:") === 0) {
      report.conflicts.push(
        "Row " +
          rowNumber +
          ": Device_ID " +
          deviceId +
          " is legacy-only (the legacy model column has a different composition than the client's manufacturer|model hash input), so it will not merge with a future schema v2 scan of the same PC.",
      );
    }

    report.mapped += 1;
    const scanId = "MIGRATED:" + rowNumber;
    if (Object.prototype.hasOwnProperty.call(idsByRow, deviceId)) {
      idsByRow[deviceId].push(rowNumber);
    } else {
      idsByRow[deviceId] = [rowNumber];
    }

    if (Object.prototype.hasOwnProperty.call(existingScanIds, scanId)) {
      report.skipped += 1;
      report.conflicts.push(
        "Row " +
          rowNumber +
          ": Scan_ID " +
          scanId +
          " is already in ScanHistory; skipped.",
      );
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(existingDeviceIds, deviceId)) {
      report.skipped += 1;
      report.conflicts.push(
        "Row " +
          rowNumber +
          ": Device_ID " +
          deviceId +
          " already exists in Devices; left untouched.",
      );
      continue;
    }

    accepted.push({
      rowNumber: rowNumber,
      deviceId: deviceId,
      scanId: scanId,
      fields: fields,
    });
  }

  const legacyIds = Object.keys(idsByRow);
  for (let i = 0; i < legacyIds.length; i++) {
    if (idsByRow[legacyIds[i]].length > 1) {
      report.duplicateDeviceIds.push({
        deviceId: legacyIds[i],
        rows: idsByRow[legacyIds[i]].slice(),
      });
    }
  }

  if (dry) {
    return finish();
  }
  if (report.duplicateDeviceIds.length > 0) {
    report.conflicts.push(
      "Duplicate Device_IDs found in the legacy tab (" +
        report.duplicateDeviceIds.length +
        "). Nothing was written; resolve the duplicate rows and re-run the dry run first.",
    );
    return finish();
  }
  if (accepted.length === 0) {
    return finish();
  }

  // Same lock discipline as doPost: nothing is written before the lock is held.
  const lock = LockService.getScriptLock();
  let acquired = false;
  let deviceStartRow = 0;
  let deviceColumns = 0;
  let historyStartRow = 0;
  let historyColumns = 0;
  try {
    try {
      lock.waitLock(30000);
      acquired = true;
    } catch (lockError) {
      report.conflicts.push(
        "Could not acquire the script lock within 30 s; nothing was written. Re-run the migration.",
      );
      return finish();
    }

    const deviceMatrix = [];
    const historyMatrix = [];
    for (let i = 0; i < accepted.length; i++) {
      const entry = accepted[i];
      deviceMatrix.push(
        buildRow_(
          devicesMap,
          legacyDeviceFields_(entry.fields, entry.deviceId, entry.scanId),
        ),
      );
      historyMatrix.push(
        buildRow_(
          historyMap,
          legacyHistoryFields_(entry.fields, entry.deviceId, entry.scanId),
        ),
      );
    }
    deviceStartRow = devicesSheet.getLastRow() + 1;
    deviceColumns = deviceMatrix[0].length;
    devicesSheet
      .getRange(deviceStartRow, 1, deviceMatrix.length, deviceColumns)
      .setValues(deviceMatrix);
    historyStartRow = historySheet.getLastRow() + 1;
    historyColumns = historyMatrix[0].length;
    historySheet
      .getRange(historyStartRow, 1, historyMatrix.length, historyColumns)
      .setValues(historyMatrix);
    SpreadsheetApp.flush();
    report.written = accepted.length;
  } catch (err) {
    // Clear both tabs together: a Devices-only rollback would leave ScanHistory
    // rows behind, and the next run would skip their Scan_IDs forever.
    const rolledBack = [];
    const failedCleanup = [];
    if (acquired && deviceStartRow > 0 && deviceColumns > 0) {
      try {
        devicesSheet
          .getRange(deviceStartRow, 1, accepted.length, deviceColumns)
          .clearContent();
        rolledBack.push("Devices");
      } catch (cleanupError) {
        failedCleanup.push("Devices");
      }
    }
    if (acquired && historyStartRow > 0 && historyColumns > 0) {
      try {
        historySheet
          .getRange(historyStartRow, 1, accepted.length, historyColumns)
          .clearContent();
        rolledBack.push("ScanHistory");
      } catch (cleanupError) {
        failedCleanup.push("ScanHistory");
      }
    }
    report.conflicts.push(
      "Migration write failed: " +
        (err && err.message ? String(err.message) : String(err)) +
        ". Rolled back: " +
        (rolledBack.length > 0 ? rolledBack.join(", ") : "none") +
        ".",
    );
    if (failedCleanup.length > 0) {
      report.conflicts.push(
        "Rollback could not clear " +
          failedCleanup.join(", ") +
          "; delete the newly added rows in those tabs before re-running.",
      );
    }
    report.written = 0;
  } finally {
    if (acquired) {
      lock.releaseLock();
    }
  }
  return finish();
}

// ---------------------------------------------------------------------------
// Web app endpoints
// ---------------------------------------------------------------------------

// 3. HÀM NHẬN DỮ LIỆU TỪ FILE .BAT (Phương thức POST)
function doPost(e) {
  let requestId = "";
  let deviceId = "";
  try {
    const ss = SpreadsheetApp.openByUrl(SS_URL);

    // Kill switch: Summary!A1 (or legacy Thong_Ke!A1) (MO/ON), or TM_KILL_SWITCH.
    const killSwitch = readKillSwitch_(ss);
    if (!killSwitch.on) {
      return jsonOutput_({
        status: "error",
        message:
          "System is temporarily paused! Set Summary!A1 (or Thong_Ke!A1) to ON or MO, " +
          "or set the script property TM_KILL_SWITCH to ON.",
      });
    }

    let data;
    try {
      data = JSON.parse(
        e && e.postData && e.postData.contents
          ? String(e.postData.contents)
          : "",
      );
    } catch (parseError) {
      return jsonOutput_({
        status: "invalid",
        message: "Request body is not valid JSON.",
      });
    }
    if (!data || typeof data !== "object") {
      return jsonOutput_({
        status: "invalid",
        message: "Request body must be a JSON object.",
      });
    }

    requestId = text_(data.requestId);
    const device = asObject_(data.device);
    const scan = asObject_(data.scan);
    deviceId = text_(device.deviceId).trim();
    const computerName = text_(device.computerName).trim();
    const scanId = text_(scan.scanId).trim();

    if (data.schemaVersion !== SCHEMA_VERSION) {
      return jsonOutput_({
        requestId: requestId,
        deviceId: deviceId,
        schemaVersion: SCHEMA_VERSION,
        status: "error",
        message:
          "Unsupported schemaVersion " +
          text_(data.schemaVersion) +
          ". This endpoint requires schemaVersion 2; update TM-WinCare to client v1.3.0.",
      });
    }
    if (!computerName) {
      return invalidField_(requestId, deviceId, "device.computerName");
    }
    if (!deviceId) {
      return invalidField_(requestId, deviceId, "device.deviceId");
    }
    if (!scanId) {
      return invalidField_(requestId, deviceId, "scan.scanId");
    }

    const expectedPin = String(
      PropertiesService.getScriptProperties().getProperty("TM_PIN") || "",
    ).trim();
    if (!expectedPin) {
      return jsonOutput_({
        requestId: requestId,
        deviceId: deviceId,
        status: "error",
        message:
          "Server PIN is not configured (TM_PIN). Run the setup steps in app-scripts/README.md before syncing.",
      });
    }
    const providedPin =
      data.secretPin === null || data.secretPin === undefined
        ? ""
        : String(data.secretPin).trim();
    const now = Date.now();
    const lockedMs = pinLockRemainingMs_(now);
    if (lockedMs > 0) {
      return jsonOutput_({
        requestId: requestId,
        deviceId: deviceId,
        status: "error",
        message:
          "Qua nhieu lan nhap sai ma PIN. Thu lai sau " +
          Math.ceil(lockedMs / 60000) +
          " phut.",
      });
    }
    if (providedPin !== expectedPin) {
      recordPinFailure_(now);
      return jsonOutput_({
        requestId: requestId,
        deviceId: deviceId,
        status: "error",
        message: "Sai ma PIN bao mat!",
      });
    }
    clearPinFailures_();

    const lock = LockService.getScriptLock();
    let acquired = false;
    try {
      try {
        lock.waitLock(30000);
        acquired = true;
      } catch (lockError) {
        return jsonOutput_({
          requestId: requestId,
          deviceId: deviceId,
          schemaVersion: SCHEMA_VERSION,
          status: "locked",
          message: "Another sync is in progress. Retry in a few seconds.",
        });
      }

      // Validate every tab before the first write, so a missing header cannot
      // leave a half-written scan behind.
      const tabNames = Object.keys(SCHEMA_V2);
      for (let i = 0; i < tabNames.length; i++) {
        getHeaderMap_(
          getRequiredSheet_(ss, tabNames[i]),
          SCHEMA_V2[tabNames[i]],
        );
      }

      // A retry of a scan that is already recorded writes nothing twice. It
      // repairs only the rows a crash left missing and reports success.
      const recorded = findScanRecord_(ss, scanId);
      if (recorded.found) {
        if (recorded.deviceId !== deviceId) {
          return jsonOutput_({
            requestId: requestId,
            deviceId: deviceId,
            schemaVersion: SCHEMA_VERSION,
            status: "error",
            message:
              "scanId " +
              scanId +
              " is already recorded for Device_ID " +
              recorded.deviceId +
              "; this request has " +
              deviceId +
              ". Send a new scanId.",
          });
        }
        const repaired = repairRecordedScan_(ss, data);
        SpreadsheetApp.flush();
        const isConflict = recorded.syncStatus === "conflict";
        return jsonOutput_({
          requestId: requestId,
          deviceId: deviceId,
          schemaVersion: SCHEMA_VERSION,
          status: isConflict ? "conflict" : "updated",
          deviceAction: "duplicate",
          deviceRow: findDeviceRow_(ss, deviceId),
          historyRow: recorded.historyRow,
          licenseRowsWritten: repaired,
          duplicate: true,
          message:
            "Scan " +
            scanId +
            (isConflict
              ? " was recorded as a conflict; nothing was written twice."
              : " was already recorded; nothing was written twice.") +
            (repaired > 0
              ? " Restored " + repaired + " missing licence row(s)."
              : ""),
        });
      }

      const write = {
        device: null,
        historyRow: 0,
        licenseStartRow: 0,
        licenseCount: 0,
        eventRow: 0,
      };
      let result;
      try {
        result = upsertDevice_(ss, data);
        write.device = result;
        write.historyRow = appendScanHistory_(
          ss,
          data,
          result.action,
          result.row,
        );
        if (result.action !== "conflict") {
          const licenses = appendLicenses_(ss, data);
          write.licenseStartRow = licenses.startRow;
          write.licenseCount = licenses.count;
        }
        write.eventRow = appendSyncEvent_(ss, data, result.action, result.row);
        SpreadsheetApp.flush();
      } catch (writeError) {
        const rollback = rollbackPostWrite_(ss, write);
        return jsonOutput_({
          requestId: requestId,
          deviceId: deviceId,
          schemaVersion: SCHEMA_VERSION,
          status: "error",
          message:
            "Write failed: " +
            (writeError && writeError.message
              ? String(writeError.message)
              : String(writeError)) +
            ". Rolled back: " +
            (rollback.cleared.length > 0
              ? rollback.cleared.join(", ")
              : "none") +
            (rollback.failed.length > 0
              ? "; rollback failed for " + rollback.failed.join(", ")
              : "") +
            ". Retry the same scanId without editing the sheet first.",
        });
      }

      const application = {
        requestId: requestId,
        deviceId: deviceId,
        deviceAction: result.action,
        deviceRow: result.row,
        historyRow: write.historyRow,
        licenseRowsWritten: write.licenseCount,
        schemaVersion: SCHEMA_VERSION,
        status: result.action,
      };
      if (result.action === "conflict") {
        application.message =
          "Device_ID " +
          deviceId +
          " exists on more than one Devices row. Nothing was written to Devices; " +
          "a human must merge the duplicate rows before this machine can sync.";
      }
      return jsonOutput_(application);
    } finally {
      if (acquired) {
        lock.releaseLock();
      }
    }
  } catch (err) {
    return jsonOutput_({
      requestId: requestId,
      deviceId: deviceId,
      status: "error",
      message: err && err.message ? String(err.message) : String(err),
    });
  }
}

function invalidField_(requestId, deviceId, field) {
  return jsonOutput_({
    requestId: requestId,
    deviceId: deviceId,
    status: "invalid",
    field: field,
    message: "Missing required field: " + field,
  });
}

// Hàm xử lý khi mở link Web App trực tiếp trên trình duyệt (GET)
function doGet(e) {
  return jsonOutput_({
    status: "online",
    message:
      "API Quan ly Ban quyen Windows & Office dang hoat dong tot! Hay gui du lieu tu file .bat (POST).",
  });
}

function getFormConfigForBat() {
  const form = FormApp.openById("15eXdwkeOJHru6jANl-rA0SlQEg_PXNCSF-fYbPL5RJI");
  const items = form.getItems();
  const sampleResponse = form.createResponse();

  const placeholders = [
    "__TEN_MAY__",
    "__UUID__",
    "__MODEL__",
    "__SERIAL__",
    "__WIN_VER__",
    "Da kich hoat",
    "__WIN_KEY__",
    "__OFF_VER__",
    "Da kich hoat",
    "__OFF_KEY__",
    "__GHI_CHU__",
  ];

  items.forEach((item, idx) => {
    const val = placeholders[idx] || "";
    if (item.getType() === FormApp.ItemType.TEXT) {
      sampleResponse.withItemResponse(item.asTextItem().createResponse(val));
    } else if (item.getType() === FormApp.ItemType.PARAGRAPH_TEXT) {
      sampleResponse.withItemResponse(
        item.asParagraphTextItem().createResponse(val),
      );
    } else if (item.getType() === FormApp.ItemType.MULTIPLE_CHOICE) {
      sampleResponse.withItemResponse(
        item.asMultipleChoiceItem().createResponse(val),
      );
    }
  });

  Logger.log("=== COPY 2 DONG DUOI DAY DAN VAO FILE .BAT ===");
  Logger.log('$GOOGLE_FORM_URL = "' + form.getPublishedUrl() + '"');
  Logger.log('$PREFILL_TEMPLATE = "' + sampleResponse.toPrefilledUrl() + '"');
}
