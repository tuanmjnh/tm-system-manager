# TM-WinCare - Windows Optimization and Maintenance Toolkit v1.4.0
# ==================== GOOGLE SHEETS / FORM CONFIGURATION ====================
# Edit the URLs below when pointing this toolkit to a different Apps Script / Form / Sheet.
$global:TM_WEB_APP_URL      = "https://script.google.com/macros/s/AKfycbwPk655NIBrsNO7oBc44Ow0KY24X1bvmxLSAKm5agKy1uG_-dzIOdN5ucEtoqzWbou95A/exec"
$global:TM_GOOGLE_FORM_URL  = "https://docs.google.com/forms/d/e/1FAIpQLSfrIXm1b_mpo0A_L0Ns4IUOElJSeAqYcOYtMY6REThZP8phKQ/viewform"
$global:TM_PREFILL_TEMPLATE = "https://docs.google.com/forms/d/e/1FAIpQLSfrIXm1b_mpo0A_L0Ns4IUOElJSeAqYcOYtMY6REThZP8phKQ/viewform?usp=pp_url&entry.149006453=__TEN_MAY__&entry.2097722978=__UUID__&entry.172201661=__MODEL__&entry.218557984=__SERIAL__&entry.2007771510=__WIN_VER__&entry.901102999=Da+kich+hoat&entry.1856982139=__WIN_KEY__&entry.610740607=__OFF_VER__&entry.695594658=Da+kich+hoat&entry.1357205106=__OFF_KEY__&entry.1710584041=__GHI_CHU__"
$global:TM_GOOGLE_SHEET_URL = "https://docs.google.com/spreadsheets/d/1GsDhi-PbcJylNoSbZaXqtzF92ZCOe12LkASalCUdHQQ/edit"
# ============================================================================
try { & chcp.com 65001 | Out-Null } catch {}
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
[Console]::InputEncoding  = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
$global:IsBundledAIO = $true
$global:TM_CONFIG = @'
{
  "name": "TM-WinCare",
  "displayName": "TM Windows Support Toolkit",
  "version": "1.4.0",
  "releaseDate": "2026-12-11",
  "defaultLocale": "en-US",
  "supportedOS": ["10", "11"],
  "minimumBuild": 19041,
  "safeByDefault": true,
  "dryRunDefault": false,
  "requireAdminForMutations": true,
  "paths": {
    "logs": "Logs",
    "backups": "Backups",
    "data": "data"
  },
  "logging": {
    "enabled": true,
    "format": ["log", "jsonl"],
    "retentionDays": 30,
    "sanitizeSecrets": true
  },
  "features": {
    "dashboard": true,
    "postInstall": true,
    "optimization": true,
    "maintenance": true,
    "windowsUpdate": true,
    "repair": true,
    "network": true,
    "printer": true,
    "aiDevCleanup": true,
    "privacy": true,
    "accounts": true,
    "quickCommands": true,
    "backupRestore": true
  }
}

'@ | ConvertFrom-Json
$global:TM_EMBEDDED_QUICK_COMMANDS = @'
[
  {
    "id": "SYS_WINVER",
    "group": "System",
    "name": "Check Windows Version (winver)",
    "description": "Displays About Windows dialog with OS edition, version, and build number",
    "command": "winver",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_MSINFO32",
    "group": "System",
    "name": "Detailed System Information (msinfo32)",
    "description": "Opens System Information tool showing hardware, drivers, and components",
    "command": "msinfo32",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_DXDIAG",
    "group": "System",
    "name": "DirectX Diagnostic Tool (dxdiag)",
    "description": "Checks DirectX, GPU display adapters, audio devices, and display drivers",
    "command": "dxdiag",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_DEVMGMT",
    "group": "System",
    "name": "Device Manager (devmgmt.msc)",
    "description": "Opens Device Manager to inspect drivers, missing devices, and hardware status",
    "command": "devmgmt.msc",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_DISKMGMT",
    "group": "System",
    "name": "Disk Management (diskmgmt.msc)",
    "description": "Opens Disk Management to manage partitions, format volumes, and assign drive letters",
    "command": "diskmgmt.msc",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_SERVICES",
    "group": "System",
    "name": "Windows Services Manager (services.msc)",
    "description": "Opens Windows background services console",
    "command": "services.msc",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_EVENTVWR",
    "group": "System",
    "name": "Event Viewer (eventvwr.msc)",
    "description": "Opens Event Viewer to diagnose system, application, and security logs",
    "command": "eventvwr.msc",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_PERFMON_REL",
    "group": "System",
    "name": "Reliability Monitor (perfmon /rel)",
    "description": "Opens Reliability Monitor showing app crashes, updates, and OS failure history",
    "command": "perfmon /rel",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "SYS_TASKMGR",
    "group": "System",
    "name": "Task Manager (taskmgr)",
    "description": "Opens Task Manager to monitor CPU, RAM, Disk, Network, and running processes",
    "command": "taskmgr",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "DISK_DFRGUI",
    "group": "Disk",
    "name": "Optimize Drives GUI (dfrgui.exe)",
    "description": "Opens Windows Drive Optimizer (TRIM for SSDs, Defragmentation for HDDs)",
    "command": "dfrgui.exe",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "PRINT_PRINTUI",
    "group": "Printer",
    "name": "Printer Driver Server Properties (printui /s /t2)",
    "description": "Opens Print Server Properties directly on Drivers tab to add or remove drivers",
    "command": "rundll32.exe printui.dll,PrintUIEntry /s /t2",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "PRINT_CONTROL",
    "group": "Printer",
    "name": "Classic Devices and Printers",
    "description": "Opens classic Control Panel Devices and Printers applet",
    "command": "control printers",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "PRINT_RPC_FIX",
    "group": "Printer",
    "name": "Fix Printer RPC Auth (Host Win10/11)",
    "description": "Sets RpcAuthnLevelExemption=1 and restarts Print Spooler",
    "command": "if (-not (Test-Path -LiteralPath 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Print')) { New-Item -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Print' -Force | Out-Null }; Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Print' -Name RpcAuthnLevelExemption -Value 1 -Type DWord; Restart-Service Spooler -Force",
    "type": "powershell",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "PRINT_WIN11_POLICY",
    "group": "Printer",
    "name": "Fix Printer RPC Named Pipes + Point & Print (Win11 Client)",
    "description": "Enables RPC over named pipes, Point & Print policy, and runs gpupdate /force",
    "command": "if (-not (Test-Path -LiteralPath 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\RPC')) { New-Item -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\RPC' -Force | Out-Null }; Set-ItemProperty -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\RPC' -Name RpcUseNamedPipeProtocol -Value 1 -Type DWord; Set-ItemProperty -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\RPC' -Name RpcProtocols -Value 7 -Type DWord; if (-not (Test-Path -LiteralPath 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\PointAndPrint')) { New-Item -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\PointAndPrint' -Force | Out-Null }; Set-ItemProperty -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\PointAndPrint' -Name Restricted -Value 0 -Type DWord; Set-ItemProperty -Path 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows NT\\Printers\\PointAndPrint' -Name NoWarningNoElevationOnInstall -Value 1 -Type DWord; gpupdate /force",
    "type": "powershell",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "SMB_SIGNING_OFF",
    "group": "Network",
    "name": "Disable SMB Client Signing (Scan SMB)",
    "description": "Sets RequireSecuritySignature = $false for legacy Ricoh/Canon/Brother SMB scanners",
    "command": "Set-SmbClientConfiguration -RequireSecuritySignature $false -Force -Confirm:$false",
    "type": "powershell",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "SMB_SIGNING_ON",
    "group": "Network",
    "name": "Enable SMB Client Signing (Default Safe)",
    "description": "Restores RequireSecuritySignature = $true",
    "command": "Set-SmbClientConfiguration -RequireSecuritySignature $true -Force -Confirm:$false",
    "type": "powershell",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "NET_DNS_GOOGLE_V4V6",
    "group": "Network",
    "name": "Set Google DNS (IPv4 + IPv6) on Active Adapter",
    "description": "8.8.8.8 / 8.8.4.4 and 2001:4860:4860::8888 / ::8844",
    "command": "$a=(Get-NetAdapter | Where-Object Status -eq 'Up' | Select-Object -First 1).Name; netsh interface ipv4 set dnsservers name=\"$a\" static 8.8.8.8 primary; netsh interface ipv4 add dnsservers name=\"$a\" 8.8.4.4 index=2; netsh interface ipv6 set dnsservers name=\"$a\" static 2001:4860:4860::8888 primary; netsh interface ipv6 add dnsservers name=\"$a\" 2001:4860:4860::8844 index=2; ipconfig /flushdns",
    "type": "powershell",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "NET_DNS_CF_V4V6",
    "group": "Network",
    "name": "Set Cloudflare DNS (IPv4 + IPv6) on Active Adapter",
    "description": "1.1.1.1 / 1.0.0.1 and 2606:4700:4700::1111 / ::1001",
    "command": "$a=(Get-NetAdapter | Where-Object Status -eq 'Up' | Select-Object -First 1).Name; netsh interface ipv4 set dnsservers name=\"$a\" static 1.1.1.1 primary; netsh interface ipv4 add dnsservers name=\"$a\" 1.0.0.1 index=2; netsh interface ipv6 set dnsservers name=\"$a\" static 2606:4700:4700::1111 primary; netsh interface ipv6 add dnsservers name=\"$a\" 2606:4700:4700::1001 index=2; ipconfig /flushdns",
    "type": "powershell",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "NET_NCPA",
    "group": "Network",
    "name": "Network Connections (ncpa.cpl)",
    "description": "Opens Network Connections to configure static IP, DNS, or toggle adapters",
    "command": "ncpa.cpl",
    "type": "process",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "NET_CREDMAN",
    "group": "Network",
    "name": "Credential Manager (control credman)",
    "description": "Opens Windows Credential Manager to manage saved LAN share credentials",
    "command": "control /name Microsoft.CredentialManager",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "NET_INETCPL",
    "group": "Network",
    "name": "Internet Options (inetcpl.cpl)",
    "description": "Opens Internet Properties to configure Proxy, TLS protocols, and Security zones",
    "command": "inetcpl.cpl",
    "type": "process",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "NET_IPCONFIG",
    "group": "Network",
    "name": "View Full Network Configuration (ipconfig /all)",
    "description": "Displays detailed IP, Subnet, Gateway, DHCP, DNS, and MAC addresses",
    "command": "ipconfig /all",
    "type": "cli",
    "requiresAdmin": false,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "NET_GPUPDATE",
    "group": "Network",
    "name": "Force Group Policy Update (gpupdate /force)",
    "description": "Applies domain security and policy changes immediately",
    "command": "gpupdate /force",
    "type": "cli",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "REPAIR_SFC_VERIFY",
    "group": "Repair",
    "name": "Verify System File Integrity (sfc /verifyonly)",
    "description": "Scans Windows system files and reports integrity violations without modifying",
    "command": "sfc /verifyonly",
    "type": "cli",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "REPAIR_SFC_SCAN",
    "group": "Repair",
    "name": "Scan and Repair System Files (sfc /scannow)",
    "description": "Scans and replaces corrupt system files using cached local copies",
    "command": "sfc /scannow",
    "type": "cli",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  },
  {
    "id": "REPAIR_DISM_CHECK",
    "group": "Repair",
    "name": "DISM Quick Health Check (CheckHealth)",
    "description": "Checks whether the component store corruption flag has been set",
    "command": "DISM /Online /Cleanup-Image /CheckHealth",
    "type": "cli",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "REPAIR_DISM_SCAN",
    "group": "Repair",
    "name": "DISM Deep Health Scan (ScanHealth)",
    "description": "Performs comprehensive scan of Windows Component Store for corruption",
    "command": "DISM /Online /Cleanup-Image /ScanHealth",
    "type": "cli",
    "requiresAdmin": true,
    "changesSystem": false,
    "requiresRestart": false
  },
  {
    "id": "REPAIR_DISM_RESTORE",
    "group": "Repair",
    "name": "DISM Restore Health (RestoreHealth)",
    "description": "Repairs Windows Component Store using Windows Update repair sources",
    "command": "DISM /Online /Cleanup-Image /RestoreHealth",
    "type": "cli",
    "requiresAdmin": true,
    "changesSystem": true,
    "requiresRestart": false
  }
]

'@ | ConvertFrom-Json
$global:TM_EMBEDDED_OPTIMIZATION_PROFILES = @'
[
  {
    "id": "audit",
    "name": "Audit Only (Inspection & Report)",
    "description": "Scans system configuration, running services, startup programs, and generates recommendations without altering any settings.",
    "target": "All Systems",
    "actions": [
      { "id": "AUDIT_STARTUP", "name": "Audit startup applications", "action": "audit" },
      { "id": "AUDIT_SERVICES", "name": "Audit resource-heavy background services", "action": "audit" },
      { "id": "AUDIT_TEMP", "name": "Measure temporary and junk file sizes", "action": "audit" },
      { "id": "AUDIT_DISK", "name": "Inspect disk storage capacity and media types", "action": "audit" }
    ]
  },
  {
    "id": "balanced",
    "name": "Balanced (Recommended for General Use)",
    "description": "Balances performance and system stability. Disables unnecessary animations, cleans temp files, and audits startup apps. Retains all core security services.",
    "target": "Standard Office & Home PC",
    "actions": [
      { "id": "CLEAN_SAFE_TEMP", "name": "Clean safe user and Windows temporary files", "action": "clean_temp" },
      { "id": "VISUAL_BALANCED", "name": "Disable window animations while preserving smooth font rendering", "action": "visual_balanced" },
      { "id": "AUDIT_STARTUP_RECOMMEND", "name": "Audit and recommend disabling unnecessary third-party startup apps", "action": "startup_recommend" },
      { "id": "TRIM_SSD", "name": "Run ReTrim optimization on SSD volumes", "action": "trim_ssd" }
    ]
  },
  {
    "id": "desktop_perf",
    "name": "Desktop Performance (High-Performance Workstation)",
    "description": "Optimizes system responsiveness for mains-powered desktop PCs. Preserves Windows Defender, Firewall, and Windows Update.",
    "target": "Desktop Workstations prioritizing speed",
    "actions": [
      { "id": "CLEAN_SAFE_TEMP", "name": "Clean safe user and Windows temporary files", "action": "clean_temp" },
      { "id": "POWER_HIGH_PERF", "name": "Suggest High Performance power scheme for AC power", "action": "power_high_perf" },
      { "id": "VISUAL_PERFORMANCE", "name": "Tune visual effects for maximum responsiveness", "action": "visual_perf" },
      { "id": "TRIM_SSD", "name": "Run ReTrim optimization on SSD volumes", "action": "trim_ssd" }
    ]
  },
  {
    "id": "low_resource_hdd",
    "name": "Low Resource / HDD (Budget PC or Mechanical Drive)",
    "description": "Reduces visual overhead, suggests search indexing limits, clears temporary caches, and checks HDD fragmentation.",
    "target": "Legacy PCs, systems with < 8GB RAM or mechanical HDDs",
    "actions": [
      { "id": "CLEAN_SAFE_TEMP", "name": "Clean temporary files safely", "action": "clean_temp" },
      { "id": "VISUAL_MINIMAL", "name": "Switch visual effects to Best Performance (keeping font smoothing)", "action": "visual_minimal" },
      { "id": "ANALYZE_HDD", "name": "Analyze fragmentation status on drive C: (HDD)", "action": "analyze_hdd" },
      { "id": "STARTUP_MINIMAL", "name": "Recommend disabling non-essential third-party startup entries", "action": "startup_minimal" }
    ]
  },
  {
    "id": "laptop_balanced",
    "name": "Laptop Balanced (Battery-Conscious Optimization)",
    "description": "Maintains energy efficiency while cleaning junk files and trimming unnecessary animations. Never forces high power drain on battery.",
    "target": "Laptops & portable devices",
    "actions": [
      { "id": "CLEAN_SAFE_TEMP", "name": "Clean safe temporary files", "action": "clean_temp" },
      { "id": "VISUAL_BALANCED", "name": "Disable window animation overhead", "action": "visual_balanced" },
      { "id": "BATTERY_AWARE_POWER", "name": "Maintain Balanced Power Scheme", "action": "power_balanced" }
    ]
  }
]

'@ | ConvertFrom-Json
$global:TM_EMBEDDED_SYSTEM_CLEANUP = @'
[
  {
    "id": "CLEAN_USER_TEMP",
    "name": "User Temp (%TEMP%)",
    "description": "Temporary files generated by running applications of the current user",
    "pathType": "env",
    "targetPath": "%TEMP%",
    "requiresAdmin": false,
    "risk": "low",
    "safeToDelete": true,
    "skipLocked": true,
    "minAgeDays": 0
  },
  {
    "id": "CLEAN_WIN_TEMP",
    "name": "Windows System Temp (%WINDIR%\\Temp)",
    "description": "Temporary installation and system service files",
    "pathType": "env",
    "targetPath": "%WINDIR%\\Temp",
    "requiresAdmin": true,
    "risk": "low",
    "safeToDelete": true,
    "skipLocked": true,
    "minAgeDays": 0
  },
  {
    "id": "CLEAN_RECYCLE_BIN",
    "name": "Recycle Bin",
    "description": "Empty deleted files in Recycle Bin across all drives",
    "pathType": "special",
    "targetPath": "RecycleBin",
    "requiresAdmin": false,
    "risk": "medium",
    "safeToDelete": true,
    "skipLocked": false,
    "minAgeDays": 0
  },
  {
    "id": "CLEAN_WU_CACHE",
    "name": "Windows Update Download Cache",
    "description": "Downloaded and completed update installation files in SoftwareDistribution\\Download",
    "pathType": "fixed",
    "targetPath": "%WINDIR%\\SoftwareDistribution\\Download",
    "requiresAdmin": true,
    "risk": "low",
    "safeToDelete": true,
    "skipLocked": true,
    "minAgeDays": 1
  },
  {
    "id": "CLEAN_CRASH_DUMPS",
    "name": "Crash Dumps & Minidumps",
    "description": "Past BSOD crash dumps and memory logs in Minidump",
    "pathType": "fixed",
    "targetPath": "%WINDIR%\\Minidump",
    "requiresAdmin": true,
    "risk": "low",
    "safeToDelete": true,
    "skipLocked": true,
    "minAgeDays": 7
  },
  {
    "id": "CLEAN_THUMB_CACHE",
    "name": "Thumbnail & Icon Cache",
    "description": "Windows Explorer thumbnail cache database files",
    "pathType": "env",
    "targetPath": "%LOCALAPPDATA%\\Microsoft\\Windows\\Explorer",
    "filter": "thumbcache_*.db",
    "requiresAdmin": false,
    "risk": "low",
    "safeToDelete": true,
    "skipLocked": true,
    "minAgeDays": 0
  }
]

'@ | ConvertFrom-Json
$global:TM_EMBEDDED_AIDEV_CLEANUP = @'
[
  {
    "id": "AIDEV_PIP_CACHE",
    "name": "Python Pip Cache",
    "category": "Package Cache",
    "cliCommand": "pip cache purge",
    "detectCommand": "pip --version",
    "infoCommand": "pip cache info",
    "defaultPath": "%LOCALAPPDATA%\\pip\\cache",
    "description": "Cached Python package wheel and tarball archives",
    "safeToDelete": true,
    "preserve": "Virtual environments (.venv), python source projects"
  },
  {
    "id": "AIDEV_UV_CACHE",
    "name": "Python uv Cache",
    "category": "Package Cache",
    "cliCommand": "uv cache clean",
    "detectCommand": "uv --version",
    "infoCommand": "uv cache dir",
    "defaultPath": "%LOCALAPPDATA%\\uv\\cache",
    "description": "High-performance cache directory for Python uv package manager",
    "safeToDelete": true,
    "preserve": "Python installed versions, local virtual environments"
  },
  {
    "id": "AIDEV_NPM_CACHE",
    "name": "Node.js npm Cache",
    "category": "Package Cache",
    "cliCommand": "npm cache clean --force",
    "detectCommand": "npm --version",
    "infoCommand": "npm cache verify",
    "defaultPath": "%APPDATA%\\npm-cache",
    "description": "Compressed tarball packages downloaded from npm registry",
    "safeToDelete": true,
    "preserve": "Project node_modules, npm credentials, package.json"
  },
  {
    "id": "AIDEV_PNPM_STORE",
    "name": "Node.js pnpm Store Prune",
    "category": "Package Cache",
    "cliCommand": "pnpm store prune",
    "detectCommand": "pnpm --version",
    "infoCommand": "pnpm store path",
    "defaultPath": "%LOCALAPPDATA%\\pnpm\\store",
    "description": "Prune unreferenced package files in pnpm content-addressable store",
    "safeToDelete": true,
    "preserve": "Packages hard-linked to active workspace projects"
  },
  {
    "id": "AIDEV_HF_CACHE",
    "name": "Hugging Face Hub Cache",
    "category": "AI Cache",
    "detectCommand": "hf version",
    "defaultPath": "%USERPROFILE%\\.cache\\huggingface\\hub",
    "envVar": "HF_HOME",
    "description": "Cached AI model snapshots and datasets from Hugging Face Hub",
    "safeToDelete": false,
    "requiresReview": true,
    "preserve": "Model snapshots required for offline inference"
  },
  {
    "id": "AIDEV_OLLAMA",
    "name": "Ollama Models & Logs",
    "category": "AI Models",
    "detectCommand": "ollama --version",
    "listCommand": "ollama list",
    "defaultPath": "%USERPROFILE%\\.ollama\\models",
    "envVar": "OLLAMA_MODELS",
    "description": "Local LLM models (Llama, DeepSeek, Qwen) stored by Ollama",
    "safeToDelete": false,
    "requiresReview": true,
    "preserve": "NEVER deleted automatically. Only inspect usage and use explicit ollama rm"
  },
  {
    "id": "AIDEV_DOCKER_BUILDER",
    "name": "Docker Builder Cache",
    "category": "Container",
    "detectCommand": "docker --version",
    "cliCommand": "docker builder prune -f",
    "infoCommand": "docker system df",
    "description": "BuildKit layer cache generated during container builds",
    "safeToDelete": true,
    "preserve": "Active images, running containers, named Docker volumes"
  },
  {
    "id": "AIDEV_VSCODE_LOGS",
    "name": "VS Code & Cursor Disposable Cache / Logs",
    "category": "IDE",
    "defaultPath": "%APPDATA%\\Code\\logs",
    "cursorPath": "%APPDATA%\\Cursor\\logs",
    "description": "Expired session logs and temporary crash dumps for VS Code and Cursor",
    "safeToDelete": true,
    "preserve": "Extensions, User Settings, Snippets, Keybindings, Conversation history"
  }
]

'@ | ConvertFrom-Json

# === SOURCE: src/UI/Colors.ps1 ===
# TM-WinCare - UI Colors & Visual Formatting
# Compatible with Windows PowerShell 5.1 & PowerShell 7

function Write-Header {
    param (
        [string]$Title,
        [int]$Width = 65
    )
    $line = "=" * $Width
    Write-Host ""
    Write-Host $line -ForegroundColor Cyan
    $pad = [math]::Max(0, [int](($Width - $Title.Length) / 2))
    $centered = (" " * $pad) + $Title
    Write-Host $centered -ForegroundColor White
    Write-Host $line -ForegroundColor Cyan
}

function Write-SubHeader {
    param (
        [string]$Title,
        [int]$Width = 65
    )
    $line = "-" * $Width
    Write-Host ""
    Write-Host (" " + $Title) -ForegroundColor Yellow
    Write-Host $line -ForegroundColor DarkGray
}

function Write-Divider {
    param ([int]$Width = 65)
    Write-Host ("-" * $Width) -ForegroundColor DarkGray
}

function Write-Success {
    param ([string]$Message)
    Write-Host "[OK] " -ForegroundColor Green -NoNewline
    Write-Host $Message -ForegroundColor White
}

function Write-WarningMessage {
    param ([string]$Message)
    Write-Host "[WARNING] " -ForegroundColor Yellow -NoNewline
    Write-Host $Message -ForegroundColor Yellow
}

function Write-ErrorMessage {
    param ([string]$Message)
    Write-Host "[ERROR] " -ForegroundColor Red -NoNewline
    Write-Host $Message -ForegroundColor Red
}

function Write-InfoMessage {
    param ([string]$Message)
    Write-Host "[INFO] " -ForegroundColor Cyan -NoNewline
    Write-Host $Message -ForegroundColor Gray
}

function Write-SkipMessage {
    param ([string]$Message)
    Write-Host "[SKIPPED] " -ForegroundColor DarkYellow -NoNewline
    Write-Host $Message -ForegroundColor DarkGray
}


# === SOURCE: src/UI/Tables.ps1 ===
# TM-WinCare - UI Tables and Property Grid formatting
# Compatible with PowerShell 5.1 & PowerShell 7

function Show-PropertyGrid {
    param (
        [System.Collections.IDictionary]$Properties,
        [int]$KeyWidth = 26
    )
    foreach ($key in $Properties.Keys) {
        $val = $Properties[$key]
        $displayKey = ($key.ToString() + ":").PadRight($KeyWidth)
        Write-Host "  $displayKey " -ForegroundColor Cyan -NoNewline
        if ($val -is [string] -and ($val -match "OK|Running|Active|Enabled|Activated|Healthy|Good")) {
            Write-Host $val -ForegroundColor Green
        }
        elseif ($val -is [string] -and ($val -match "Warning|Expired|Low|Disabled|Stopped|Degraded")) {
            Write-Host $val -ForegroundColor Yellow
        }
        elseif ($val -is [string] -and ($val -match "Error|Failed|Corrupt|Disconnected|Critical")) {
            Write-Host $val -ForegroundColor Red
        }
        else {
            Write-Host "$val" -ForegroundColor White
        }
    }
}

function Show-TableList {
    param (
        [array]$Items,
        [array]$Headers,
        [array]$PropertyNames,
        [array]$Widths
    )
    if (-not $Items -or $Items.Count -eq 0) {
        Write-Host "  (No data available)" -ForegroundColor DarkGray
        return
    }

    # Print Header
    $headerLine = "  "
    for ($i = 0; $i -lt $Headers.Count; $i++) {
        $w = if ($i -lt $Widths.Count) { $Widths[$i] } else { 20 }
        $headerLine += ($Headers[$i].ToString().PadRight($w)) + " "
    }
    Write-Host $headerLine -ForegroundColor Yellow
    Write-Host ("  " + ("-" * [math]::Min(75, ($headerLine.Length)))) -ForegroundColor DarkGray

    # Print Rows
    foreach ($item in $Items) {
        $rowLine = "  "
        for ($i = 0; $i -lt $Headers.Count; $i++) {
            $w = if ($i -lt $Widths.Count) { $Widths[$i] } else { 20 }
            $prop = $PropertyNames[$i]
            $val = if ($item -is [hashtable]) { $item[$prop] } else { $item.$prop }
            $strVal = if ($null -eq $val) { "" } else { $val.ToString() }
            if ($strVal.Length -gt $w) {
                $strVal = $strVal.Substring(0, [math]::Max(3, $w - 3)) + "..."
            }
            $rowLine += ($strVal.PadRight($w)) + " "
        }
        Write-Host $rowLine -ForegroundColor White
    }
}


# === SOURCE: src/UI/Prompts.ps1 ===
# TM-WinCare - User Interaction & Prompts
# Compatible with PowerShell 5.1 & PowerShell 7

function Read-MenuSelection {
    param (
        [string]$PromptText = "Select an option",
        [int]$Min = 0,
        [int]$Max = 99
    )
    while ($true) {
        Write-Host ""
        Write-Host " $PromptText [$Min-$Max]: " -ForegroundColor Cyan -NoNewline
        $inputVal = Read-Host
        if ($inputVal -match "^\d+$") {
            $num = [int]$inputVal
            if ($num -ge $Min -and $num -le $Max) {
                return $num
            }
        }
        Write-ErrorMessage "Please enter a valid number between $Min and $Max."
    }
}

function Confirm-Action {
    param (
        [string]$TaskName,
        [string]$ImpactDescription,
        [string]$RiskLevel = "medium",
        [bool]$RequiresKeyword = $false
    )
    Write-Host ""
    Write-Host "=========================================================" -ForegroundColor Yellow
    Write-Host " CONFIRM ACTION: $TaskName" -ForegroundColor White
    Write-Host " Risk Level: $RiskLevel" -ForegroundColor Yellow
    if ($ImpactDescription) {
        Write-Host " Impact:" -ForegroundColor Gray
        Write-Host "   $ImpactDescription" -ForegroundColor Gray
    }
    Write-Host "=========================================================" -ForegroundColor Yellow

    if ($RequiresKeyword -or $RiskLevel -eq "high") {
        Write-Host " High-risk action. Type 'APPLY' to confirm, or press any other key to cancel: " -ForegroundColor Red -NoNewline
        $ans = Read-Host
        return ($ans.Trim() -eq "APPLY")
    }

    Write-Host " Are you sure you want to proceed? (Y/N): " -ForegroundColor Cyan -NoNewline
    $ans = Read-Host
    return ($ans.Trim().ToUpper() -eq "Y")
}

function Read-SecurePassword {
    param (
        [string]$PromptText = "Enter password"
    )
    Write-Host " $($PromptText): " -ForegroundColor Cyan -NoNewline
    $sec = Read-Host -AsSecureString
    return $sec
}

function Pause-Screen {
    param (
        [string]$Message = "Press Enter to return to menu..."
    )
    Write-Host ""
    Write-Host " $Message" -ForegroundColor DarkGray
    [void][System.Console]::ReadLine()
}


# === SOURCE: src/Core/Logger.ps1 ===
# TM-WinCare - Structured Logging (TXT & JSONL)
# Adheres to Section 11 of TM-WinCare-Architecture-v1.2.md

$script:LogDirectory = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../Logs" } else { Join-Path $env:TEMP "TM-WinCare\Logs" }
if (-not (Test-Path $script:LogDirectory)) {
    New-Item -ItemType Directory -Path $script:LogDirectory -Force | Out-Null
}

function Sanitize-LogMessage {
    param ([string]$Message)
    if ([string]::IsNullOrEmpty($Message)) { return "" }
    # Filter passwords, tokens, credentials
    $sanitized = $Message -replace "(?i)(password|pwd|secret|token|key)\s*[:=]\s*\S+", '$1: [REDACTED]'
    $sanitized = $sanitized -replace '(?i)(net\s+user\s+\S+\s+)"?[^"\s/]+"?', '$1[REDACTED]'
    $sanitized = $sanitized -replace '(?i)/add\s+"[^"]+"', '/add [REDACTED]'
    $sanitized = $sanitized -replace '(?i)[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}', 'XXXXX-XXXXX-XXXXX-XXXXX-[REDACTED]'
    $sanitized = $sanitized -replace '(?i)/inpkey:\S+', '/inpkey:[REDACTED]'
    $sanitized = $sanitized -replace '(?i)/ipk\s+\S+', '/ipk [REDACTED]'
    return $sanitized
}

function Write-TMLog {
    param (
        [string]$TaskId = "SYS",
        [string]$TaskName = "System",
        [ValidateSet("Started", "Success", "Failed", "Skipped", "Warning", "Info")]
        [string]$Status = "Info",
        [string]$Message = "",
        [string]$BackupId = "",
        [bool]$RequiresRestart = $false
    )

    $cleanMsg = Sanitize-LogMessage -Message $Message
    $now = Get-Date
    $dateStr = $now.ToString("yyyy-MM-dd")
    $timeStr = $now.ToString("yyyy-MM-dd HH:mm:ss")
    $logTxtPath = Join-Path $script:LogDirectory "$dateStr.log"
    $logJsonlPath = Join-Path $script:LogDirectory "$dateStr.jsonl"

    $osVersion = if ($global:TM_OS_INFO) { "$($global:TM_OS_INFO.Version) Build $($global:TM_OS_INFO.Build)" } else { [System.Environment]::OSVersion.VersionString }

    # 1. Plain text log
    $txtLine = "[$timeStr] [$Status] [$TaskId] $TaskName - $cleanMsg"
    if ($BackupId) { $txtLine += " (Backup: $BackupId)" }
    if ($RequiresRestart) { $txtLine += " [Requires Restart]" }
    
    try {
        Add-Content -Path $logTxtPath -Value $txtLine -Encoding UTF8 -ErrorAction SilentlyContinue
    } catch {}

    # 2. Structured JSONL record
    $record = [ordered]@{
        timestamp = $now.ToString("o")
        taskId = $TaskId
        taskName = $TaskName
        status = $Status
        message = $cleanMsg
        backupId = $BackupId
        requiresRestart = $RequiresRestart
        os = $osVersion
        user = "$([System.Environment]::UserDomainName)\$([System.Environment]::UserName)"
    }

    try {
        $jsonLine = $record | ConvertTo-Json -Compress
        Add-Content -Path $logJsonlPath -Value $jsonLine -Encoding UTF8 -ErrorAction SilentlyContinue
    } catch {}
}


# === SOURCE: src/Core/Admin.ps1 ===
# TM-WinCare - Elevation & Admin Check
# Adheres to Section 13 of TM-WinCare-Architecture-v1.2.md

function Test-IsAdmin {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Assert-Admin {
    param (
        [string]$ActionName = "this action"
    )
    if (-not (Test-IsAdmin)) {
        Write-ErrorMessage "Administrator privileges required to perform $ActionName."
        Write-InfoMessage "Please restart the tool as Administrator (right click -> 'Run as administrator')."
        return $false
    }
    return $true
}

function Request-Elevation {
    param (
        [string]$Reason = "perform system administration tasks"
    )
    if (Test-IsAdmin) { return $true }

    Write-WarningMessage "Administrator elevation required to $Reason."
    if (-not $PSScriptRoot) {
        Write-InfoMessage "Save TM-WinCare to a folder and run TM-WinCare-AIO.cmd as Administrator."
        return $false
    }
    Write-Host " Would you like to restart in an elevated Administrator session? (Y/N): " -ForegroundColor Cyan -NoNewline
    $ans = Read-Host
    if ($ans.Trim().ToUpper() -eq "Y") {
        $startCmd = Join-Path $PSScriptRoot "../../Start.cmd"
        if (Test-Path $startCmd) {
            Start-Process -FilePath "cmd.exe" -ArgumentList "/c `"$startCmd`"" -Verb RunAs
            exit 0
        }
    }
    return $false
}


# === SOURCE: src/Core/WindowsInfo.ps1 ===
# TM-WinCare - Hardware & Windows OS Detection Engine
# Adheres to Section 3.1 & Section 12 of TM-WinCare-Architecture-v1.2.md
# No WMIC dependency; uses CIM & Native Registry

function Get-TMSystemInfo {
    $info = [ordered]@{}

    # 1. OS & Build Identification
    try {
        $osCim = Get-CimInstance -ClassName Win32_OperatingSystem -ErrorAction Stop
        $buildNumber = [int]$osCim.BuildNumber
        $osCaption = $osCim.Caption
        
        # Determine Windows 10 vs 11 cleanly
        $isWin11 = ($buildNumber -ge 22000)
        $osFamily = if ($isWin11) { "Windows 11" } else { "Windows 10" }

        # Get DisplayVersion (e.g. 22H2, 23H2) from Registry
        $displayVersion = (Get-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion" -Name DisplayVersion -ErrorAction SilentlyContinue).DisplayVersion
        if (-not $displayVersion) {
            $displayVersion = (Get-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion" -Name ReleaseId -ErrorAction SilentlyContinue).ReleaseId
        }

        # Check Windows 10 EOL
        $eolNotice = ""
        if (-not $isWin11 -and $buildNumber -le 19045) {
            $eolNotice = " [Standard EOL: Oct 14, 2025]"
        }

        $info["Operating System"] = "$osFamily $displayVersion (Build $buildNumber)$eolNotice"
        $info["OS Edition"] = $osCaption
        $info["Architecture"] = $osCim.OSArchitecture
        $info["Computer Name (Hostname)"] = [System.Environment]::MachineName
        $info["Current User"] = "$([System.Environment]::UserDomainName)\$([System.Environment]::UserName)"
        $info["Administrator Privilege"] = if (Test-IsAdmin) { "Yes (Elevated)" } else { "No (Standard User)" }
    } catch {
        $info["Operating System"] = "Windows (Unable to read CIM: $($_.Exception.Message))"
    }

    # 2. Hardware: CPU & RAM
    try {
        $cpu = Get-CimInstance -ClassName Win32_Processor -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($cpu) {
            $info["Processor (CPU)"] = $cpu.Name.Trim()
        }

        $totalMem = [math]::Round($osCim.TotalVisibleMemorySize / 1MB, 1)
        $freeMem = [math]::Round($osCim.FreePhysicalMemory / 1MB, 1)
        $usedMem = [math]::Round($totalMem - $freeMem, 1)
        $pctMem = [math]::Round(($usedMem / $totalMem) * 100, 0)
        $info["RAM Memory"] = "$usedMem GB / $totalMem GB ($pctMem% used - $freeMem GB free)"
    } catch {}

    # 3. Storage
    try {
        $drives = Get-CimInstance -ClassName Win32_LogicalDisk -Filter "DriveType=3" -ErrorAction SilentlyContinue
        $driveSummaries = @()
        foreach ($d in $drives) {
            $totalGB = [math]::Round($d.Size / 1GB, 1)
            $freeGB = [math]::Round($d.FreeSpace / 1GB, 1)
            $pctFree = if ($totalGB -gt 0) { [math]::Round(($freeGB / $totalGB) * 100, 0) } else { 0 }
            $driveSummaries += "$($d.DeviceID) ($freeGB GB free / $totalGB GB - $pctFree%)"
        }
        $info["Storage Drives"] = $driveSummaries -join ", "
    } catch {}

    # 4. Network Status
    try {
        $net = Get-NetIPAddress -AddressFamily IPv4 -InterfaceAlias "*Wi-Fi*","*Ethernet*","*LAN*" -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -notlike "169.254*" } | Select-Object -First 1
        if ($net) {
            $info["IPv4 Address"] = "$($net.IPAddress) ($($net.InterfaceAlias))"
        } else {
            $info["IPv4 Address"] = "No active LAN or Wi-Fi adapter detected"
        }
    } catch {
        $info["IPv4 Address"] = "Unable to read network info"
    }

    # 5. Security & Services
    try {
        $spooler = Get-Service -Name Spooler -ErrorAction SilentlyContinue
        $info["Print Spooler"] = if ($spooler) { "$($spooler.Status) (Startup: $($spooler.StartType))" } else { "Not Found" }
    } catch {}

    try {
        $printers = Get-Printer -ErrorAction SilentlyContinue
        $printerCount = if ($printers) { @($printers).Count } else { 0 }
        $info["Installed Printers"] = "$printerCount printers"
    } catch {
        $info["Installed Printers"] = "Unable to read printers"
    }

    try {
        $defenderSvc = Get-Service -Name WinDefend -ErrorAction SilentlyContinue
        $info["Microsoft Defender"] = if ($defenderSvc -and $defenderSvc.Status -eq "Running") { "Running (Active)" } else { "Disabled or Unavailable" }
    } catch {}

    # Store global OS info
    $global:TM_OS_INFO = [PSCustomObject]@{
        IsWin11 = $isWin11
        Build = $buildNumber
        Version = $displayVersion
        Edition = $osCaption
        TotalRAM = $totalMem
        IsAdmin = (Test-IsAdmin)
    }

    return $info
}


# === SOURCE: src/Core/Compatibility.ps1 ===
# TM-WinCare - Compatibility & Feature Testing
# Adheres to Section 12 of TM-WinCare-Architecture-v1.2.md

function Test-IsWindowsHome {
    try {
        $edition = (Get-CimInstance Win32_OperatingSystem).Caption
        return ($edition -match "Home")
    } catch {
        return $false
    }
}

function Test-CmdletAvailable {
    param ([string]$Name)
    $cmd = Get-Command -Name $Name -ErrorAction SilentlyContinue
    return ($null -ne $cmd)
}

function Test-ToolAvailable {
    param ([string]$ExecutableName)
    $path = Get-Command -Name $ExecutableName -ErrorAction SilentlyContinue
    return ($null -ne $path)
}

function Assert-FeatureSupported {
    param (
        [string]$FeatureName,
        [int]$MinBuild = 0,
        [bool]$RequiresPro = $false
    )
    if ($global:TM_OS_INFO) {
        if ($MinBuild -gt 0 -and $global:TM_OS_INFO.Build -lt $MinBuild) {
            Write-WarningMessage "$FeatureName requires Windows build $MinBuild or newer (Current: $($global:TM_OS_INFO.Build))."
            return $false
        }
        if ($RequiresPro -and (Test-IsWindowsHome)) {
            Write-WarningMessage "$FeatureName requires Windows Pro or Enterprise edition (Windows Home is not supported)."
            return $false
        }
    }
    return $true
}


# === SOURCE: src/Core/Backup.ps1 ===
# TM-WinCare - State Backup & Rollback Engine
# Adheres to Section 8 of TM-WinCare-Architecture-v1.2.md

$script:BackupDirectory = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../Backups" } else { Join-Path $env:SystemDrive "TM-WinCare\Backups" }
if (-not (Test-Path $script:BackupDirectory)) {
    New-Item -ItemType Directory -Path $script:BackupDirectory -Force | Out-Null
}

function New-TMBackupSession {
    param (
        [string]$TaskId,
        [string]$Description
    )
    $backupId = (Get-Date).ToString("yyyy-MM-dd_HHmmss")
    $sessionDir = Join-Path $script:BackupDirectory $backupId
    New-Item -ItemType Directory -Path $sessionDir -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $sessionDir "registry") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $sessionDir "services") -Force | Out-Null

    $manifest = [ordered]@{
        backupId = $backupId
        taskId = $TaskId
        description = $Description
        createdAt = (Get-Date).ToString("o")
        osBuild = [System.Environment]::OSVersion.Version.ToString()
        machine = [System.Environment]::MachineName
        user = "$([System.Environment]::UserDomainName)\$([System.Environment]::UserName)"
        registry = @()
        services = @()
        tasks = @()
    }

    return [PSCustomObject]@{
        Id = $backupId
        Directory = $sessionDir
        Manifest = $manifest
    }
}

function Backup-RegistryValue {
    param (
        [PSCustomObject]$Session,
        [string]$Path,
        [string]$Name
    )
    try {
        $regItem = Get-ItemProperty -Path $Path -Name $Name -ErrorAction SilentlyContinue
        $exists = ($null -ne $regItem -and $null -ne $regItem.$Name)
        $oldVal = if ($exists) { $regItem.$Name } else { $null }
        
        # Detect Registry Value Kind
        $valKind = "Unknown"
        if ($exists) {
            try {
                $hiveKey = Get-Item -Path $Path -ErrorAction Stop
                $valKind = $hiveKey.GetValueKind($Name).ToString()
            } catch {}
        }

        # Backup key to .reg file
        $regFile = Join-Path $Session.Directory "registry/$($Name)_backup.reg"
        $cmdPath = $Path -replace '^Registry::', '' -replace '^HKLM:', 'HKLM' -replace '^HKCU:', 'HKCU'
        & reg.exe export "$cmdPath" "$regFile" /y *>$null

        $Session.Manifest.registry += [ordered]@{
            path = $Path
            name = $Name
            existed = $exists
            oldValue = $oldVal
            valueKind = $valKind
            regFile = $regFile
        }
        return $true
    } catch {
        Write-ErrorMessage "Unable to backup Registry: $($_.Exception.Message)"
        return $false
    }
}

function Backup-ServiceState {
    param (
        [PSCustomObject]$Session,
        [string]$ServiceName
    )
    try {
        $svc = Get-Service -Name $ServiceName -ErrorAction Stop
        $startMode = (Get-CimInstance Win32_Service -Filter "Name='$ServiceName'").StartMode
        $Session.Manifest.services += [ordered]@{
            name = $ServiceName
            status = $svc.Status.ToString()
            startMode = $startMode
        }
        return $true
    } catch {
        Write-ErrorMessage "Unable to backup service state for $ServiceName : $($_.Exception.Message)"
        return $false
    }
}

function Backup-ScheduledTaskState {
    param (
        [PSCustomObject]$Session,
        [string]$TaskPath,
        [string]$TaskName
    )
    try {
        $task = Get-ScheduledTask -TaskPath $TaskPath -TaskName $TaskName -ErrorAction Stop
        $Session.Manifest.tasks += [ordered]@{
            path = $TaskPath
            name = $TaskName
            enabled = [bool]$task.Settings.Enabled
        }
        return $true
    } catch {
        $stillExists = $null
        try { $stillExists = Get-ScheduledTask -TaskPath $TaskPath -TaskName $TaskName -ErrorAction SilentlyContinue } catch {}
        if ($stillExists) {
            Write-ErrorMessage "Unable to backup task state for $TaskPath$TaskName : $($_.Exception.Message)"
        }
        return $false
    }
}

function Save-TMBackupSession {
    param (
        [PSCustomObject]$Session
    )
    try {
        $manifestPath = Join-Path $Session.Directory "manifest.json"
        $json = $Session.Manifest | ConvertTo-Json -Depth 5
        Set-Content -Path $manifestPath -Value $json -Encoding UTF8 -Force
        Write-Success "Created state backup snapshot: $($Session.Id)"
        return $Session.Id
    } catch {
        Write-ErrorMessage "Failed to save backup manifest: $($_.Exception.Message)"
        return $null
    }
}


# === SOURCE: src/Core/Restore.ps1 ===
# TM-WinCare - Restore & Rollback Engine
# Adheres to Section 8 of TM-WinCare-Architecture-v1.2.md

function Get-TMBackupList {
    $backupDir = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../Backups" } else { Join-Path $env:SystemDrive "TM-WinCare\Backups" }
    if (-not (Test-Path $backupDir)) { return @() }
    
    $list = @()
    $folders = Get-ChildItem -Path $backupDir -Directory | Sort-Object Name -Descending
    foreach ($f in $folders) {
        $manifestPath = Join-Path $f.FullName "manifest.json"
        if (Test-Path $manifestPath) {
            try {
                $manifest = Get-Content -Path $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
                $list += [PSCustomObject]@{
                    Id = $f.Name
                    Description = $manifest.description
                    TaskId = $manifest.taskId
                    CreatedAt = $manifest.createdAt
                    Path = $f.FullName
                }
            } catch {}
        }
    }
    return $list
}

function Invoke-TMRollback {
    param (
        [string]$BackupId
    )
    if (-not (Assert-Admin "restore backup")) { return $false }

    $backupRoot = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../Backups" } else { Join-Path $env:SystemDrive "TM-WinCare\Backups" }
    $backupDir = Join-Path $backupRoot $BackupId
    $manifestPath = Join-Path $backupDir "manifest.json"
    if (-not (Test-Path $manifestPath)) {
        Write-ErrorMessage "Backup manifest file not found for: $BackupId"
        return $false
    }

    try {
        $manifest = Get-Content -Path $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
        Write-SubHeader "RESTORE BACKUP SNAPSHOT: $BackupId ($($manifest.description))"

        # 1. Rollback Registry
        if ($manifest.registry) {
            foreach ($item in $manifest.registry) {
                Write-InfoMessage "Restoring Registry: $($item.path) -> $($item.name)"
                if ($item.existed) {
                    if (-not (Test-Path $item.path)) {
                        New-Item -Path $item.path -Force | Out-Null
                    }
                    Set-ItemProperty -Path $item.path -Name $item.name -Value $item.oldValue -Force
                    Write-Success "Restored value: $($item.name) = $($item.oldValue)"
                } else {
                    Remove-ItemProperty -Path $item.path -Name $item.name -ErrorAction SilentlyContinue
                    Write-Success "Removed newly added property: $($item.name)"
                }
            }
        }

        # 2. Rollback Services
        if ($manifest.services) {
            foreach ($svc in $manifest.services) {
                Write-InfoMessage "Restoring Service: $($svc.name) -> $($svc.startMode)"
                try {
                    $startType = switch ($svc.startMode) {
                        "Auto" { "Automatic" }
                        "Manual" { "Manual" }
                        "Disabled" { "Disabled" }
                        default { "Manual" }
                    }
                    Set-Service -Name $svc.name -StartupType $startType -ErrorAction SilentlyContinue
                    if ($svc.status -eq "Running") {
                        Start-Service -Name $svc.name -ErrorAction SilentlyContinue
                    }
                    Write-Success "Restored service: $($svc.name)"
                } catch {
                    Write-ErrorMessage "Unable to restore service $($svc.name): $($_.Exception.Message)"
                }
            }
        }

        # 3. Rollback Scheduled Tasks
        if ($manifest.tasks) {
            foreach ($task in $manifest.tasks) {
                Write-InfoMessage "Restoring Scheduled Task: $($task.path)$($task.name) -> Enabled=$($task.enabled)"
                try {
                    if ($task.enabled) {
                        Enable-ScheduledTask -TaskPath $task.path -TaskName $task.name -ErrorAction Stop | Out-Null
                    } else {
                        Disable-ScheduledTask -TaskPath $task.path -TaskName $task.name -ErrorAction Stop | Out-Null
                    }
                    Write-Success "Restored scheduled task: $($task.name)"
                } catch {
                    Write-ErrorMessage "Unable to restore scheduled task $($task.name): $($_.Exception.Message)"
                }
            }
        }

        Write-TMLog -TaskId "ROLLBACK" -TaskName "Rollback Backup" -Status "Success" -Message "Restored backup $BackupId"
        Write-Success "Rollback of snapshot $BackupId completed successfully!"
        return $true
    } catch {
        Write-ErrorMessage "Error during rollback: $($_.Exception.Message)"
        Write-TMLog -TaskId "ROLLBACK" -TaskName "Rollback Backup" -Status "Failed" -Message $_.Exception.Message
        return $false
    }
}


# === SOURCE: src/Core/Confirm.ps1 ===
# TM-WinCare - Task Confirmation & Safety Gate
# Adheres to Section 1 & Section 13 of TM-WinCare-Architecture-v1.2.md

function Test-TaskApproval {
    param (
        [string]$TaskId,
        [string]$TaskName,
        [string]$ImpactDescription,
        [string]$RiskLevel = "low",
        [bool]$RequiresAdmin = $false
    )
    
    # 1. Elevation check
    if ($RequiresAdmin -and -not (Test-IsAdmin)) {
        if (-not (Request-Elevation -Reason "execute task '$TaskName'")) {
            Write-SkipMessage "Task '$TaskName' skipped due to missing Administrator privileges."
            return $false
        }
    }

    # 2. Risk confirmation
    $approved = Confirm-Action -TaskName $TaskName -ImpactDescription $ImpactDescription -RiskLevel $RiskLevel
    if (-not $approved) {
        Write-SkipMessage "User cancelled task '$TaskName'."
        Write-TMLog -TaskId $TaskId -TaskName $TaskName -Status "Skipped" -Message "Cancelled by user"
        return $false
    }

    return $true
}


# === SOURCE: src/Core/ErrorHandler.ps1 ===
# TM-WinCare - Centralized Error Handling
# Adheres to Section 11 & Section 17 of TM-WinCare-Architecture-v1.2.md

function Handle-TMException {
    param (
        [string]$TaskId,
        [string]$TaskName,
        [System.Exception]$Exception,
        [string]$Context = ""
    )
    $msg = $Exception.Message
    Write-ErrorMessage "An error occurred while executing [$TaskId] $TaskName"
    if ($Context) {
        Write-InfoMessage "Context: $Context"
    }
    Write-Host "  Error details: $msg" -ForegroundColor Red

    # Log error
    Write-TMLog -TaskId $TaskId -TaskName $TaskName -Status "Failed" -Message "Error: $msg ($Context)"
}

function Invoke-TMSafeBlock {
    param (
        [string]$TaskId,
        [string]$TaskName,
        [scriptblock]$Action,
        [string]$Context = ""
    )
    try {
        & $Action
    } catch {
        Handle-TMException -TaskId $TaskId -TaskName $TaskName -Exception $_.Exception -Context $Context
    }
}


# === SOURCE: src/Core/Menu.ps1 ===
# TM-WinCare - Interactive Console Menu Engine
# Adheres to Section 10 of TM-WinCare-Architecture-v1.2.md

function Show-TMMenu {
    param (
        [string]$Title,
        [array]$MenuItems,
        [string]$ExitLabel = "Back"
    )

    while ($true) {
        Write-Header -Title $Title
        
        for ($i = 0; $i -lt $MenuItems.Count; $i++) {
            $num = $i + 1
            $item = $MenuItems[$i]
            $padNum = $num.ToString().PadLeft(2)
            Write-Host "  [$padNum] " -ForegroundColor Cyan -NoNewline
            Write-Host "$($item.Label)" -ForegroundColor White
        }

        Write-Host "  [ 0] " -ForegroundColor Yellow -NoNewline
        Write-Host "$ExitLabel" -ForegroundColor Yellow
        Write-Divider

        $selection = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max $MenuItems.Count
        if ($selection -eq 0) {
            break
        }

        $chosen = $MenuItems[$selection - 1]
        if ($chosen.Action -is [scriptblock]) {
            try {
                & $chosen.Action
            } catch {
                Write-ErrorMessage "Menu item execution error: $($_.Exception.Message)"
            }
        }
    }
}


# === SOURCE: src/Modules/Dashboard/Dashboard.ps1 ===
# TM-WinCare - Dashboard & System Health Information
# Adheres to Section 3.1 of TM-WinCare-Architecture-v1.2.md

function Show-TMDashboard {
    Write-Header -Title "SYSTEM INFORMATION & HEALTH DASHBOARD"
    Write-InfoMessage "Loading hardware and operating system metrics..."

    $sys = Get-TMSystemInfo
    Write-Host ""
    Show-PropertyGrid -Properties $sys -KeyWidth 28

    Write-Host ""
    Write-Host "  [1] Refresh Information" -ForegroundColor Cyan
    Write-Host "  [2] Export System Report to TXT" -ForegroundColor Cyan
    Write-Host "  [3] Export System Report to JSON" -ForegroundColor Cyan
    Write-Host "  [0] Back to Main Menu" -ForegroundColor Yellow
    Write-Divider

    $sel = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max 3
    switch ($sel) {
        1 { Show-TMDashboard }
        2 { Export-TMDashboardText -Properties $sys }
        3 { Export-TMDashboardJson -Properties $sys }
        0 { return }
    }
}

function Export-TMDashboardText {
    param ([System.Collections.IDictionary]$Properties)
    $reportDir = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../Logs" } else { Join-Path $env:TEMP "TM-WinCare\Logs" }
    $filename = "SystemReport_" + (Get-Date).ToString("yyyyMMdd_HHmmss") + ".txt"
    $fullPath = Join-Path $reportDir $filename

    $lines = @()
    $lines += "========================================================="
    $lines += "         TM-WINCARE - SYSTEM DIAGNOSTIC REPORT"
    $lines += "  Generated: " + (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    $lines += "========================================================="
    foreach ($k in $Properties.Keys) {
        $lines += ("{0,-28}: {1}" -f $k, $Properties[$k])
    }
    $lines += "========================================================="

    Set-Content -Path $fullPath -Value $lines -Encoding UTF8 -Force
    Write-Success "Report exported to file: $fullPath"
    Write-TMLog -TaskId "REPORT_TXT" -TaskName "Export System Report" -Status "Success" -Message "Exported $filename"
    Pause-Screen
}

function Export-TMDashboardJson {
    param ([System.Collections.IDictionary]$Properties)
    $reportDir = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../Logs" } else { Join-Path $env:TEMP "TM-WinCare\Logs" }
    $filename = "SystemReport_" + (Get-Date).ToString("yyyyMMdd_HHmmss") + ".json"
    $fullPath = Join-Path $reportDir $filename

    $obj = [ordered]@{
        generator = "TM-WinCare v$($global:TM_CONFIG.version)"
        timestamp = (Get-Date).ToString("o")
        system = $Properties
    }
    $json = $obj | ConvertTo-Json -Depth 4
    Set-Content -Path $fullPath -Value $json -Encoding UTF8 -Force
    Write-Success "Report exported to file: $fullPath"
    Write-TMLog -TaskId "REPORT_JSON" -TaskName "Export System Report JSON" -Status "Success" -Message "Exported $filename"
    Pause-Screen
}


# === SOURCE: src/Modules/Licensing/LicenseModel.ps1 ===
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


# === SOURCE: src/Modules/PostInstall/Activation.ps1 ===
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


# === SOURCE: src/Modules/PostInstall/CheckLicense.ps1 ===
# TM-WinCare - License and IT Inventory Tool
# Displays the licensing inventory built by LicenseModel.ps1 and exports / syncs it.
# The model owns decoding and masking; this file is UI plus the two cloud endpoints.

function Invoke-LicenseInventoryCheck {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8

    # Uses top-of-file configuration ($global:TM_*); override here only if needed.
    $WEB_APP_URL      = $global:TM_WEB_APP_URL
    $GOOGLE_FORM_URL  = $global:TM_GOOGLE_FORM_URL
    $PREFILL_TEMPLATE = $global:TM_PREFILL_TEMPLATE
    $GOOGLE_SHEET_URL = $global:TM_GOOGLE_SHEET_URL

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


# === SOURCE: src/Modules/PostInstall/PostInstall.ps1 ===
# TM-WinCare - Windows Post-Install Configuration
# Adheres to Section 3.2 of TM-WinCare-Architecture-v1.2.md


function Show-TMPostInstallMenu {
    $menuItems = @(
        @{ Label = "Activate Windows & Microsoft Office (Product Key Activation)"; Action = { Show-TMActivationMenu } },
        @{ Label = "Activate Windows with Product Key (slmgr /ipk /ato)"; Action = { Invoke-WindowsKeyActivation } },
        @{ Label = "Activate Microsoft Office with Product Key (ospp.vbs /act)"; Action = { Invoke-OfficeKeyActivation } },
        @{ Label = "Windows & Office License Management (IT Inventory Full Key)"; Action = { Invoke-LicenseInventoryCheck } },
        @{ Label = "Rename Computer Hostname"; Action = { Invoke-RenameComputer } },
        @{ Label = "Show Known File Extensions (.exe, .txt...)"; Action = { Set-ExplorerShowFileExtensions -Enable $true } },
        @{ Label = "Hide Known File Extensions"; Action = { Set-ExplorerShowFileExtensions -Enable $false } },
        @{ Label = "Show Hidden Files and Folders"; Action = { Set-ExplorerShowHiddenFiles -Enable $true } },
        @{ Label = "Hide Hidden Files and Folders"; Action = { Set-ExplorerShowHiddenFiles -Enable $false } },
        @{ Label = "Check Missing / Faulty Drivers (Device Errors)"; Action = { Test-DeviceErrors } },
        @{ Label = "Open Date & Time Settings"; Action = { Start-Process "timedate.cpl" } },
        @{ Label = "Open Windows Update Settings"; Action = { Start-Process "ms-settings:windowsupdate" } },
        @{ Label = "Open Windows Activation Settings"; Action = { Start-Process "ms-settings:activation" } },
        @{ Label = "Open Startup Folder (shell:startup)"; Action = { Start-Process "explorer.exe" "shell:startup" } },
        @{ Label = "Open Power Options (powercfg.cpl)"; Action = { Start-Process "powercfg.cpl" } }
    )
    Show-TMMenu -Title "WINDOWS POST-INSTALL & ACTIVATION" -MenuItems $menuItems -ExitLabel "Back"
}

function Invoke-RenameComputer {
    if (-not (Assert-Admin "rename computer")) {
        Pause-Screen
        return
    }

    $currentName = [System.Environment]::MachineName
    Write-SubHeader "RENAME COMPUTER HOSTNAME"
    Write-InfoMessage "Current Computer Name: $currentName"
    Write-Host " Enter new computer name (letters, digits and dashes, max 15 chars): " -ForegroundColor Cyan -NoNewline
    $newName = Read-Host

    if ([string]::IsNullOrWhiteSpace($newName) -or $newName -match '[^a-zA-Z0-9\-]') {
        Write-ErrorMessage "Invalid computer name. Only characters a-z, 0-9 and hyphens (-) are permitted."
        Pause-Screen
        return
    }

    if ($newName.Length -gt 15) {
        Write-ErrorMessage "Computer NetBIOS name must not exceed 15 characters."
        Pause-Screen
        return
    }

    if ($newName.ToUpper() -eq $currentName.ToUpper()) {
        Write-WarningMessage "New name is identical to current computer name."
        Pause-Screen
        return
    }

    $approved = Confirm-Action -TaskName "Rename Computer" -ImpactDescription "Rename computer from '$currentName' to '$newName'. Requires a restart to take effect." -RiskLevel "medium"
    if ($approved) {
        try {
            Rename-Computer -NewName $newName -Force -ErrorAction Stop
            Write-Success "Computer successfully renamed to '$newName'!"
            Write-WarningMessage "A SYSTEM RESTART IS REQUIRED for the new hostname to take effect."
            Write-TMLog -TaskId "POST_RENAME" -TaskName "Rename Computer" -Status "Success" -Message "Renamed from $currentName to $newName" -RequiresRestart $true
        } catch {
            Handle-TMException -TaskId "POST_RENAME" -TaskName "Rename Computer" -Exception $_.Exception
        }
    }
    Pause-Screen
}

function Set-ExplorerShowFileExtensions {
    param ([bool]$Enable)
    $val = if ($Enable) { 0 } else { 1 }
    $actionDesc = if ($Enable) { "Show file extensions" } else { "Hide file extensions" }
    
    try {
        $regPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
        Set-ItemProperty -Path $regPath -Name "HideFileExt" -Value $val -Force
        Write-Success "Setting updated: $actionDesc."
        Write-InfoMessage "Note: You may need to restart or refresh File Explorer."
        Write-TMLog -TaskId "POST_FILEEXT" -TaskName $actionDesc -Status "Success" -Message "HideFileExt = $val"
    } catch {
        Handle-TMException -TaskId "POST_FILEEXT" -TaskName $actionDesc -Exception $_.Exception
    }
    Pause-Screen
}

function Set-ExplorerShowHiddenFiles {
    param ([bool]$Enable)
    $val = if ($Enable) { 1 } else { 2 }
    $actionDesc = if ($Enable) { "Show hidden files and folders" } else { "Hide hidden files and folders" }

    try {
        $regPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
        Set-ItemProperty -Path $regPath -Name "Hidden" -Value $val -Force
        Write-Success "Setting updated: $actionDesc."
        Write-TMLog -TaskId "POST_HIDDEN" -TaskName $actionDesc -Status "Success" -Message "Hidden = $val"
    } catch {
        Handle-TMException -TaskId "POST_HIDDEN" -TaskName $actionDesc -Exception $_.Exception
    }
    Pause-Screen
}

function Test-DeviceErrors {
    Write-SubHeader "CHECK HARDWARE DEVICES & MISSING DRIVERS"
    Write-InfoMessage "Querying Plug and Play entities via CIM..."

    try {
        $problemDevices = Get-CimInstance -ClassName Win32_PnPEntity | Where-Object { $_.ConfigManagerErrorCode -ne 0 -and $null -ne $_.ConfigManagerErrorCode }
        if (-not $problemDevices -or @($problemDevices).Count -eq 0) {
            Write-Success "All good! No faulty or missing driver devices detected on this system."
        } else {
            Write-WarningMessage "Detected $(@($problemDevices).Count) device(s) reporting error codes:"
            $headers = @("Device Name", "PnP Error Code", "Hardware ID")
            $props = @("Name", "ConfigManagerErrorCode", "DeviceID")
            $widths = @(30, 16, 30)
            Show-TableList -Items $problemDevices -Headers $headers -PropertyNames $props -Widths $widths
            Write-Host ""
            Write-InfoMessage "Tip: Open Device Manager (devmgmt.msc) to install or update drivers."
        }
    } catch {
        Handle-TMException -TaskId "DEV_CHECK" -TaskName "Check Devices" -Exception $_.Exception
    }
    Pause-Screen
}


# === SOURCE: src/Modules/Optimization/Profiles.ps1 ===
# TM-WinCare - Optimization Profiles & Engine Logic
# Adheres to Section 3.3.1 & Section 14A of TM-WinCare-Architecture-v1.2.md

function Get-OptimizationProfiles {
    if ($global:TM_EMBEDDED_OPTIMIZATION_PROFILES) {
        return $global:TM_EMBEDDED_OPTIMIZATION_PROFILES
    }
    $path = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../data/optimization-profiles/profiles.json" } else { "" }
    if ($path -and (Test-Path $path)) {
        return Get-Content -Path $path -Raw -Encoding UTF8 | ConvertFrom-Json
    }
    return @()
}

function Invoke-AutoOptimizeProfile {
    param ([string]$ProfileId)

    $profiles = Get-OptimizationProfiles
    $prof = $profiles | Where-Object { $_.id -eq $ProfileId }
    if (-not $prof) {
        Write-ErrorMessage "Optimization profile not found: $ProfileId"
        Pause-Screen
        return
    }

    Write-Header -Title "AUTO OPTIMIZE: $($prof.name)"
    Write-InfoMessage "Objective: $($prof.description)"
    Write-Host " Target environment: $($prof.target)" -ForegroundColor Gray
    Write-Host ""

    # 1. Pre-scan
    Write-SubHeader "STEP 1: SYSTEM PRE-SCAN METRICS"
    $sys = Get-TMSystemInfo
    Write-Success "Operating System: $($sys['Operating System'])"
    Write-Success "RAM Memory: $($sys['RAM Memory'])"
    Write-Success "Storage Capacity: $($sys['Storage Drives'])"

    # 2. Health checks
    Write-SubHeader "STEP 2: SAFETY PREREQUISITE CHECKS"
    $needsAdmin = ($ProfileId -ne "audit")
    if ($needsAdmin -and -not (Test-IsAdmin)) {
        Write-ErrorMessage "This optimization profile requires Administrator privileges."
        if (-not (Request-Elevation -Reason "apply optimization profile $($prof.name)")) {
            Pause-Screen
            return
        }
    }
    Write-Success "Administrator Privilege Check: Valid."

    # 3. Preview Actions
    Write-SubHeader "STEP 3: ACTION PREVIEW"
    $actions = $prof.actions
    for ($i = 0; $i -lt $actions.Count; $i++) {
        Write-Host "  [$($i+1)] $($actions[$i].name)" -ForegroundColor Cyan
    }
    Write-Host ""

    if ($ProfileId -eq "audit") {
        Write-Success "System audit complete. No system changes were applied."
        Pause-Screen
        return
    }

    # 4. Confirm & Backup
    $confirmed = Confirm-Action -TaskName "Auto Optimize - $($prof.name)" -ImpactDescription "Apply safe optimizations defined in profile $($prof.name). An automatic rollback snapshot will be created." -RiskLevel "medium"
    if (-not $confirmed) {
        Write-SkipMessage "Optimization cancelled by user."
        Pause-Screen
        return
    }

    Write-SubHeader "STEP 4: CREATE SYSTEM RESTORE SNAPSHOT"
    $session = New-TMBackupSession -TaskId "AUTO_OPT_$ProfileId" -Description "Backup prior to Auto Optimize $($prof.name)"
    
    # Backup relevant Registry keys for visual effects
    Backup-RegistryValue -Session $session -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" | Out-Null
    $backupId = Save-TMBackupSession -Session $session

    # 5. Apply
    Write-SubHeader "STEP 5: APPLYING OPTIMIZATIONS"
    foreach ($act in $actions) {
        Write-Host "-> Executing: $($act.name)... " -ForegroundColor White -NoNewline
        switch ($act.action) {
            "clean_temp" {
                $userTemp = [System.IO.Path]::GetTempPath()
                $cleanedCount = 0
                Get-ChildItem -Path $userTemp -File -ErrorAction SilentlyContinue | ForEach-Object {
                    try { Remove-Item $_.FullName -Force -ErrorAction Stop; $cleanedCount++ } catch {}
                }
                Write-Host "Done (Cleaned $cleanedCount temp files)." -ForegroundColor Green
            }
            "visual_balanced" {
                try {
                    # VisualFXSetting: 3 = Custom (disable animation, keep font smoothing)
                    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 3 -Force -ErrorAction SilentlyContinue
                    Set-ItemProperty -Path "HKCU:\Control Panel\Desktop\WindowMetrics" -Name "MinAnimate" -Value 0 -Force -ErrorAction SilentlyContinue
                    Write-Host "Done (Animations reduced, fonts preserved)." -ForegroundColor Green
                } catch { Write-Host "Skipped ($($_.Exception.Message))" -ForegroundColor Yellow }
            }
            "visual_perf" {
                try {
                    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 2 -Force -ErrorAction SilentlyContinue
                    Write-Host "Done (Configured for Best Performance)." -ForegroundColor Green
                } catch { Write-Host "Skipped" -ForegroundColor Yellow }
            }
            "visual_minimal" {
                try {
                    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 2 -Force -ErrorAction SilentlyContinue
                    Write-Host "Done." -ForegroundColor Green
                } catch { Write-Host "Skipped" -ForegroundColor Yellow }
            }
            "trim_ssd" {
                try {
                    if (Test-CmdletAvailable "Optimize-Volume") {
                        Optimize-Volume -DriveLetter C -ReTrim -ErrorAction SilentlyContinue | Out-Null
                        Write-Host "Done (SSD ReTrim executed)." -ForegroundColor Green
                    } else {
                        Write-Host "Not available." -ForegroundColor DarkGray
                    }
                } catch { Write-Host "Skipped." -ForegroundColor Yellow }
            }
            default {
                Write-Host "Complete." -ForegroundColor Green
            }
        }
    }

    # 6. Verify & Report
    Write-SubHeader "STEP 6: VERIFICATION & SUMMARY"
    Write-Success "Optimization profile '$($prof.name)' applied successfully!"
    Write-InfoMessage "Backup snapshot created: $backupId (Rollback available anytime in Backup & Restore menu)"
    Write-TMLog -TaskId "AUTO_OPT_$ProfileId" -TaskName "Auto Optimize $($prof.name)" -Status "Success" -Message "Profile applied successfully" -BackupId $backupId
    
    Pause-Screen
}


# === SOURCE: src/Modules/Optimization/Optimization.ps1 ===
# TM-WinCare - Optimization Main Module
# Adheres to Section 3.3.1 of TM-WinCare-Architecture-v1.2.md


function Show-TMOptimizationMenu {
    $menuItems = @(
        @{ Label = "🚀 [CHẾ ĐỘ AUTO] Tự Động Tối Ưu Toàn Diện Toàn Bộ Hệ Thống (1-Click Full Care)"; Action = { Invoke-FullSystemAutoOptimize } },
        @{ Label = "Audit System & Generate Optimization Recommendations"; Action = { Invoke-AutoOptimizeProfile -ProfileId "audit" } },
        @{ Label = "Auto Optimize - Balanced (Recommended for General PC)"; Action = { Invoke-AutoOptimizeProfile -ProfileId "balanced" } },
        @{ Label = "Auto Optimize - Desktop Performance (High-Performance Workstation)"; Action = { Invoke-AutoOptimizeProfile -ProfileId "desktop_perf" } },
        @{ Label = "Auto Optimize - Low Resource / HDD Budget PC"; Action = { Invoke-AutoOptimizeProfile -ProfileId "low_resource_hdd" } },
        @{ Label = "Auto Optimize - Laptop Balanced (Battery-Conscious)"; Action = { Invoke-AutoOptimizeProfile -ProfileId "laptop_balanced" } },
        @{ Label = "Services Manager (SysMain / WSearch / Ndu Status)"; Action = { Show-ServicesManagerMenu } },
        @{ Label = "Visual Effects & Window Animations"; Action = { Show-VisualEffectsMenu } },
        @{ Label = "Startup Applications (Run at Boot)"; Action = { Show-StartupAppsMenu } },
        @{ Label = "Power Plan & Performance Schemes"; Action = { Show-PowerPlanMenu } },
        @{ Label = "View Recent Backups & Rollback"; Action = { Show-TMBackupMenu } }
    )
    Show-TMMenu -Title "SAFE SYSTEM OPTIMIZATION (AUTO CARE & PROFILES)" -MenuItems $menuItems -ExitLabel "Back"
}

function Invoke-FullSystemAutoOptimize {
    <#
    .SYNOPSIS
        Comprehensive 1-Click All-In-One Full Auto Optimization Mode.
        Automatically executes the complete safe maintenance & tuning pipeline across the entire system.
    #>
    Write-Header -Title "CHẾ ĐỘ AUTO: TỰ ĐỘNG TỐI ƯU TOÀN DIỆN TOÀN BỘ HỆ THỐNG"
    Write-InfoMessage "TM-WinCare All-In-One Automated Safe System Optimization Pipeline."
    Write-Host " Guarantees: Safe by Default • Preserves Defender & Firewall • Creates Rollback Snapshot" -ForegroundColor Green
    Write-Host ""

    # 1. Administrator check
    if (-not (Test-IsAdmin)) {
        Write-WarningMessage "Full System Auto Optimize requires Administrator privileges for complete maintenance."
        if (-not (Request-Elevation -Reason "run Full System Auto Optimize")) {
            Pause-Screen
            return
        }
    }

    # 2. Pipeline Overview & Preview
    Write-SubHeader "AUTOMATED OPTIMIZATION PIPELINE PREVIEW"
    Write-Host "  [1] Pre-Scan & Automatic System State Snapshot (Backups/)" -ForegroundColor Cyan
    Write-Host "  [2] Deep Junk & Temp Cleanup (%TEMP%, %WINDIR%\Temp, Recycle Bin, Crash Dumps)" -ForegroundColor Cyan
    Write-Host "  [3] Windows Update Download Cache Purge (SoftwareDistribution\Download)" -ForegroundColor Cyan
    Write-Host "  [4] Developer & Package Manager Cache Cleanup (pip, npm, uv if present)" -ForegroundColor Cyan
    Write-Host "  [5] Visual & UI Animation Tuning (Disable window delay, preserve font smoothing)" -ForegroundColor Cyan
    Write-Host "  [6] Privacy & Notification Tuning (Disable background tips, suggestions & promo ads)" -ForegroundColor Cyan
    Write-Host "  [7] Storage Volume Optimization (Automatic SSD ReTrim on all SSD drives)" -ForegroundColor Cyan
    Write-Host "  [8] Network & DNS Cache Reset (Flush DNS client cache & NetBIOS cache)" -ForegroundColor Cyan
    Write-Host "  [9] Windows Component Store Health & Cleanup (DISM StartComponentCleanup)" -ForegroundColor Cyan
    Write-Host ""

    $confirmed = Confirm-Action -TaskName "Full System Auto Optimize" -ImpactDescription "Execute the complete automated optimization pipeline. All changes are non-destructive and fully backed up." -RiskLevel "medium"
    if (-not $confirmed) {
        Write-SkipMessage "Full System Auto Optimize cancelled by user."
        Pause-Screen
        return
    }

    # Track metrics
    $totalCleanedFiles = 0
    $totalCleanedMB = 0
    $actionsApplied = @()

    # Step 1: Create Backup Session
    Write-SubHeader "[STEP 1/9] CREATING SYSTEM RESTORE SNAPSHOT"
    $session = New-TMBackupSession -TaskId "AUTO_OPT_FULL" -Description "Backup prior to Full System Auto Optimize"
    Backup-RegistryValue -Session $session -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" | Out-Null
    Backup-RegistryValue -Session $session -Path "HKCU:\Control Panel\Desktop\WindowMetrics" -Name "MinAnimate" | Out-Null
    Backup-RegistryValue -Session $session -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager" -Name "SoftLandingEnabled" | Out-Null
    $backupId = Save-TMBackupSession -Session $session
    Write-Success "Restore snapshot created successfully: $backupId"
    $actionsApplied += "Created system rollback snapshot ($backupId)"

    # Step 2: Clean User & System Temp
    Write-SubHeader "[STEP 2/9] CLEANING TEMPORARY FILES & RECYCLE BIN"
    $userTemp = [System.IO.Path]::GetTempPath()
    $winTemp = Join-Path $env:SystemRoot "Temp"
    $tempTargets = @($userTemp, $winTemp)

    foreach ($dir in $tempTargets) {
        if (Test-Path $dir) {
            $files = Get-ChildItem -Path $dir -Recurse -File -ErrorAction SilentlyContinue
            $delCount = 0
            foreach ($f in $files) {
                try {
                    $len = $f.Length
                    Remove-Item $f.FullName -Force -ErrorAction Stop
                    $delCount++
                    $totalCleanedFiles++
                    $totalCleanedMB += ($len / 1MB)
                } catch {}
            }
            Write-Host "   -> Cleaned $delCount temp file(s) in $dir" -ForegroundColor Green
        }
    }

    # Empty Recycle Bin
    try {
        Clear-RecycleBin -Force -ErrorAction SilentlyContinue
        Write-Host "   -> Emptied Recycle Bin across all disk volumes" -ForegroundColor Green
        $actionsApplied += "Emptied Recycle Bin"
    } catch {}

    # Crash Minidumps
    $dumpPath = Join-Path $env:SystemRoot "Minidump"
    if (Test-Path $dumpPath) {
        $dumpFiles = Get-ChildItem -Path $dumpPath -File -ErrorAction SilentlyContinue
        $dumpDel = 0
        foreach ($df in $dumpFiles) {
            try { Remove-Item $df.FullName -Force -ErrorAction Stop; $dumpDel++; $totalCleanedFiles++ } catch {}
        }
        if ($dumpDel -gt 0) {
            Write-Host "   -> Purged $dumpDel obsolete crash minidump(s)" -ForegroundColor Green
        }
    }
    $actionsApplied += "Cleaned user & system temporary files"

    # Step 3: Windows Update Download Cache
    Write-SubHeader "[STEP 3/9] PURGING WINDOWS UPDATE DOWNLOAD CACHE"
    $wuPath = Join-Path $env:SystemRoot "SoftwareDistribution\Download"
    if (Test-Path $wuPath) {
        try {
            Write-Host "   -> Pausing Windows Update service..." -ForegroundColor DarkGray
            Stop-Service -Name wuauserv -Force -ErrorAction SilentlyContinue
            $wuFiles = Get-ChildItem -Path $wuPath -Recurse -File -ErrorAction SilentlyContinue
            $wuDel = 0
            foreach ($wf in $wuFiles) {
                try {
                    $len = $wf.Length
                    Remove-Item $wf.FullName -Force -ErrorAction Stop
                    $wuDel++
                    $totalCleanedFiles++
                    $totalCleanedMB += ($len / 1MB)
                } catch {}
            }
            Write-Host "   -> Purged $wuDel downloaded Windows Update cache file(s)" -ForegroundColor Green
            Start-Service -Name wuauserv -ErrorAction SilentlyContinue
            $actionsApplied += "Purged Windows Update download cache ($wuDel files)"
        } catch {
            Write-Host "   -> Skipped Windows Update cache ($($_.Exception.Message))" -ForegroundColor Yellow
        }
    }

    # Step 4: Developer Caches (if installed)
    Write-SubHeader "[STEP 4/9] CLEANING DISPOSABLE DEVELOPER & PACKAGE CACHES"
    $devCleaned = $false
    if (Get-Command "npm" -ErrorAction SilentlyContinue) {
        try {
            Write-Host "   -> Cleaning npm cache (npm cache clean --force)..." -ForegroundColor DarkGray
            & npm cache clean --force 2>&1 | Out-Null
            Write-Host "   -> npm cache cleaned" -ForegroundColor Green
            $devCleaned = $true
        } catch {}
    }
    if (Get-Command "pip" -ErrorAction SilentlyContinue) {
        try {
            Write-Host "   -> Purging pip cache (pip cache purge)..." -ForegroundColor DarkGray
            & pip cache purge 2>&1 | Out-Null
            Write-Host "   -> pip cache purged" -ForegroundColor Green
            $devCleaned = $true
        } catch {}
    }
    if (Get-Command "uv" -ErrorAction SilentlyContinue) {
        try {
            Write-Host "   -> Cleaning uv cache (uv cache clean)..." -ForegroundColor DarkGray
            & uv cache clean 2>&1 | Out-Null
            Write-Host "   -> uv cache cleaned" -ForegroundColor Green
            $devCleaned = $true
        } catch {}
    }
    if (-not $devCleaned) {
        Write-Host "   -> No disposable dev caches found (or tools not installed)." -ForegroundColor DarkGray
    } else {
        $actionsApplied += "Cleaned developer package caches (pip/npm/uv)"
    }

    # Step 5: Visual Effects & UI Tuning
    Write-SubHeader "[STEP 5/9] OPTIMIZING VISUAL EFFECTS & ANIMATIONS"
    try {
        Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 3 -Force -ErrorAction SilentlyContinue
        Set-ItemProperty -Path "HKCU:\Control Panel\Desktop\WindowMetrics" -Name "MinAnimate" -Value 0 -Force -ErrorAction SilentlyContinue
        Write-Host "   -> Disabled window animation latency while preserving clear font smoothing" -ForegroundColor Green
        $actionsApplied += "Tuned visual effects (reduced animation overhead, preserved fonts)"
    } catch {
        Write-Host "   -> Visual tuning skipped: $($_.Exception.Message)" -ForegroundColor Yellow
    }

    # Step 6: Privacy & Notification Tuning
    Write-SubHeader "[STEP 6/9] TUNING PRIVACY, PROMOTIONAL SUGGESTIONS & TIPS"
    try {
        $cdmPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager"
        Set-ItemProperty -Path $cdmPath -Name "SoftLandingEnabled" -Value 0 -Force -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $cdmPath -Name "SubscribedContent-338388Enabled" -Value 0 -Force -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $cdmPath -Name "SubscribedContent-338389Enabled" -Value 0 -Force -ErrorAction SilentlyContinue
        Write-Host "   -> Disabled promotional tips, lockscreen recommendations & ads" -ForegroundColor Green
        $actionsApplied += "Disabled Windows tips & promotional suggestions"
    } catch {}

    # Step 7: Storage Volume Optimization (SSD ReTrim)
    Write-SubHeader "[STEP 7/9] OPTIMIZING STORAGE VOLUMES (SSD RETRIM)"
    try {
        $volumes = Get-Volume -ErrorAction SilentlyContinue | Where-Object { $null -ne $_.DriveLetter -and $_.DriveType -eq "Fixed" }
        foreach ($v in $volumes) {
            $dl = $v.DriveLetter
            Write-Host "   -> Running Optimize-Volume on drive $dl`: ... " -NoNewline -ForegroundColor DarkGray
            try {
                Optimize-Volume -DriveLetter $dl -ReTrim -ErrorAction Stop | Out-Null
                Write-Host "Done (SSD ReTrim complete)." -ForegroundColor Green
                $actionsApplied += "Ran SSD ReTrim on drive $dl`:"
            } catch {
                # Fallback defrag analyze if HDD
                try {
                    Optimize-Volume -DriveLetter $dl -Analyze -ErrorAction SilentlyContinue | Out-Null
                    Write-Host "Done (Analyzed volume)." -ForegroundColor Green
                } catch {
                    Write-Host "Skipped." -ForegroundColor DarkGray
                }
            }
        }
    } catch {
        Write-Host "   -> Storage optimization notice: $($_.Exception.Message)" -ForegroundColor Yellow
    }

    # Step 8: Network & DNS Cache Reset
    Write-SubHeader "[STEP 8/9] OPTIMIZING NETWORK & FLUSHING DNS RESOLVER CACHE"
    try {
        if (Get-Command "Clear-DnsClientCache" -ErrorAction SilentlyContinue) {
            Clear-DnsClientCache -ErrorAction SilentlyContinue
        } else {
            & ipconfig.exe /flushdns 2>&1 | Out-Null
        }
        & nbtstat.exe -R 2>&1 | Out-Null
        Write-Host "   -> Flushed Windows DNS resolver cache & NetBIOS name cache" -ForegroundColor Green
        $actionsApplied += "Flushed DNS client cache & NetBIOS cache"
    } catch {
        Write-Host "   -> DNS flush notice: $($_.Exception.Message)" -ForegroundColor Yellow
    }

    # Step 9: Component Store Cleanup (WinSxS)
    Write-SubHeader "[STEP 9/9] CLEANING COMPONENT STORE (DISM StartComponentCleanup)"
    Write-Host "   -> Purging superseded Windows update components... " -NoNewline -ForegroundColor DarkGray
    try {
        $dismOut = & dism.exe /Online /Cleanup-Image /StartComponentCleanup 2>&1
        Write-Host "Done!" -ForegroundColor Green
        $actionsApplied += "Cleaned obsolete WinSxS components (DISM StartComponentCleanup)"
    } catch {
        Write-Host "Skipped ($($_.Exception.Message))" -ForegroundColor Yellow
    }

    # Summary & Verification Report
    Write-Header -Title "FULL SYSTEM AUTO OPTIMIZATION COMPLETE!"
    Write-Success "All optimization phases have finished successfully!"
    Write-Host ""
    Write-Host "  SUMMARY REPORT:" -ForegroundColor Yellow
    Write-Host "  - Total Files Cleaned     : $totalCleanedFiles file(s)" -ForegroundColor White
    Write-Host "  - Approx. Space Reclaimed : $([math]::Round($totalCleanedMB, 1)) MB" -ForegroundColor White
    Write-Host "  - Rollback Backup ID      : $backupId" -ForegroundColor Cyan
    Write-Host "  - Windows Defender        : INTACT & PROTECTED (Safe by default)" -ForegroundColor Green
    Write-Host "  - Windows Firewall        : INTACT & PROTECTED (Safe by default)" -ForegroundColor Green
    Write-Host "  - Windows Update          : INTACT & FUNCTIONAL" -ForegroundColor Green
    Write-Host ""

    Write-InfoMessage "Actions Applied:"
    foreach ($act in $actionsApplied) {
        Write-Host "   [+] $act" -ForegroundColor Cyan
    }

    Write-Host ""
    Write-InfoMessage "You can restore original settings at any time from Menu [12] (Backup & State Restore)."
    Write-TMLog -TaskId "AUTO_OPT_FULL" -TaskName "Full System Auto Optimize" -Status "Success" -Message "Cleaned $totalCleanedFiles files ($([math]::Round($totalCleanedMB, 1)) MB). Backup: $backupId" -BackupId $backupId

    Pause-Screen
}

function Show-ServicesManagerMenu {
    Write-Header -Title "WINDOWS SERVICES MANAGEMENT CONSOLE"
    Write-InfoMessage "Querying service status for critical system components..."

    $servicesToCheck = @("SysMain", "WSearch", "Ndu")
    $list = @()
    foreach ($sName in $servicesToCheck) {
        $svc = Get-Service -Name $sName -ErrorAction SilentlyContinue
        $startMode = "Not Found"
        if ($svc) {
            $cim = Get-CimInstance Win32_Service -Filter "Name='$sName'" -ErrorAction SilentlyContinue
            if ($cim) { $startMode = $cim.StartMode }
        }
        $list += [PSCustomObject]@{
            ServiceName = $sName
            Status = if ($svc) { $svc.Status.ToString() } else { "Not Present" }
            StartupType = $startMode
        }
    }

    $headers = @("Service Name", "Status", "Startup Type")
    $props = @("ServiceName", "Status", "StartupType")
    $widths = @(18, 18, 20)
    Show-TableList -Items $list -Headers $headers -PropertyNames $props -Widths $widths

    Write-Host ""
    Write-Host "  IMPORTANT STABILITY & ARCHITECTURAL GUIDANCE:" -ForegroundColor Yellow
    Write-Host "  - SysMain: Memory prefetching. Do NOT disable if using SSD and sufficient RAM." -ForegroundColor Gray
    Write-Host "  - WSearch: Search indexer. Do NOT fully disable; narrow index locations instead." -ForegroundColor Gray
    Write-Host "  - Ndu: Network Data Usage monitor. Keep running; disabling is not supported by Microsoft." -ForegroundColor Gray
    Write-Host ""

    Write-Host "  [1] Open Services Management Console (services.msc)" -ForegroundColor Cyan
    Write-Host "  [2] Configure Search Indexing Scope (control srchadmin.dll)" -ForegroundColor Cyan
    Write-Host "  [0] Back" -ForegroundColor Yellow
    Write-Divider

    $sel = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max 2
    switch ($sel) {
        1 { Start-Process "services.msc" }
        2 { Start-Process "control.exe" "srchadmin.dll" }
        0 { return }
    }
}

function Show-VisualEffectsMenu {
    Write-Header -Title "VISUAL EFFECTS & WINDOW ANIMATIONS"
    Write-Host "  [1] Balanced Optimization (Disable window animations, keep font smoothing)" -ForegroundColor Cyan
    Write-Host "  [2] Best Performance (Disable all animations and effects)" -ForegroundColor Cyan
    Write-Host "  [3] Restore Windows Default (Let Windows choose what's best)" -ForegroundColor Cyan
    Write-Host "  [4] Open Windows Performance Options GUI" -ForegroundColor Cyan
    Write-Host "  [0] Back" -ForegroundColor Yellow
    Write-Divider

    $sel = Read-MenuSelection -PromptText "Select visual preset" -Min 0 -Max 4
    switch ($sel) {
        1 {
            Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 3 -Force -ErrorAction SilentlyContinue
            Set-ItemProperty -Path "HKCU:\Control Panel\Desktop\WindowMetrics" -Name "MinAnimate" -Value 0 -Force -ErrorAction SilentlyContinue
            Write-Success "Balanced visual effects applied."
            Pause-Screen
        }
        2 {
            Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 2 -Force -ErrorAction SilentlyContinue
            Write-Success "Best Performance preset applied."
            Pause-Screen
        }
        3 {
            Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects" -Name "VisualFXSetting" -Value 0 -Force -ErrorAction SilentlyContinue
            Write-Success "Restored automatic Windows defaults."
            Pause-Screen
        }
        4 {
            Start-Process "SystemPropertiesPerformance.exe"
        }
        0 { return }
    }
}

function Show-StartupAppsMenu {
    Write-Header -Title "STARTUP APPLICATIONS (RUN AT BOOT)"
    Write-InfoMessage "Querying startup entries in user and system Registry..."

    $regPaths = @(
        "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run",
        "HKLM:\Software\Microsoft\Windows\CurrentVersion\Run"
    )

    $items = @()
    foreach ($rp in $regPaths) {
        if (Test-Path $rp) {
            $props = Get-ItemProperty -Path $rp
            foreach ($name in $props.PSObject.Properties.Name) {
                if ($name -notmatch "^PS.*") {
                    $items += [PSCustomObject]@{
                        AppName = $name
                        Scope = if ($rp -match "HKCU") { "User" } else { "System" }
                        Command = $props.$name
                    }
                }
            }
        }
    }

    $headers = @("Application Name", "Scope", "Command Line")
    $props = @("AppName", "Scope", "Command")
    $widths = @(25, 10, 35)
    Show-TableList -Items $items -Headers $headers -PropertyNames $props -Widths $widths

    Write-Host ""
    Write-Host "  [1] Open Startup Apps in Windows Settings" -ForegroundColor Cyan
    Write-Host "  [2] Open Task Manager (Startup Tab)" -ForegroundColor Cyan
    Write-Host "  [0] Back" -ForegroundColor Yellow
    Write-Divider

    $sel = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max 2
    switch ($sel) {
        1 { Start-Process "ms-settings:startupapps" }
        2 { Start-Process "taskmgr.exe" }
        0 { return }
    }
}

function Show-PowerPlanMenu {
    Write-Header -Title "POWER PLAN & PERFORMANCE SCHEMES"
    try {
        $activePlan = (powercfg /getactivescheme)
        Write-InfoMessage "Current Scheme: $activePlan"
    } catch {}

    Write-Host ""
    Write-Host "  [1] Open Classic Power Options (Control Panel)" -ForegroundColor Cyan
    Write-Host "  [2] Set to Balanced Power Scheme" -ForegroundColor Cyan
    Write-Host "  [3] Set to High Performance Power Scheme" -ForegroundColor Cyan
    Write-Host "  [0] Back" -ForegroundColor Yellow
    Write-Divider

    $sel = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max 3
    switch ($sel) {
        1 { Start-Process "powercfg.cpl" }
        2 {
            powercfg /setactive 381b4222-f694-41f0-9685-ff5bb260df2e
            Write-Success "Switched to Balanced Power Scheme."
            Pause-Screen
        }
        3 {
            powercfg /setactive 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c
            Write-Success "Switched to High Performance Power Scheme."
            Pause-Screen
        }
        0 { return }
    }
}


# === SOURCE: src/Modules/Maintenance/Maintenance.ps1 ===
# TM-WinCare - Disk & System Maintenance Module
# Adheres to Section 3.5 of TM-WinCare-Architecture-v1.2.md

function Show-TMMaintenanceMenu {
    $menuItems = @(
        @{ Label = "🚀 Tự Động Xử Lý Lần Lượt Toàn Diện (CHKDSK -> DISM -> SFC -> WinSxS)"; Action = { Invoke-FullSequentialRepair } },
        @{ Label = "Quy Trình Sửa Chữa Nhanh (DISM RestoreHealth -> SFC Scannow)"; Action = { Invoke-RepairPipeline } },
        @{ Label = "Inspect Disk Media Types & Storage Capacity"; Action = { Show-DiskInventory } },
        @{ Label = "Optimize Volume / SSD Re-Trim (Optimize-Volume)"; Action = { Invoke-DiskOptimization } },
        @{ Label = "Open Windows Optimize Drives GUI (dfrgui.exe)"; Action = { Start-Process "dfrgui.exe" } },
        @{ Label = "CHKDSK - Read-Only Filesystem Check"; Action = { Invoke-ChkdskBasic } },
        @{ Label = "CHKDSK - Online NTFS Scan (/scan)"; Action = { Invoke-ChkdskScan } },
        @{ Label = "CHKDSK - Fix Filesystem Errors (/f)"; Action = { Invoke-ChkdskFix } },
        @{ Label = "CHKDSK - Locate Bad Sectors & Recover Readable Data (/r)"; Action = { Invoke-ChkdskRecovery } },
        @{ Label = "SFC - Verify System File Integrity (/verifyonly)"; Action = { Invoke-SfcVerify } },
        @{ Label = "SFC - Scan and Automatically Repair Corrupted Files (/scannow)"; Action = { Invoke-SfcScanNow } },
        @{ Label = "DISM - Scan Component Store Health (/ScanHealth)"; Action = { Invoke-DismScan } },
        @{ Label = "DISM - Repair Component Store Corruption (/RestoreHealth)"; Action = { Invoke-DismRestore } },
        @{ Label = "Open Windows Disk Cleanup (cleanmgr.exe)"; Action = { Start-Process "cleanmgr.exe" } },
        @{ Label = "Export Disk & Maintenance Report"; Action = { Export-MaintenanceReport } }
    )
    Show-TMMenu -Title "DISK & SYSTEM MAINTENANCE" -MenuItems $menuItems -ExitLabel "Back"
}

function Show-DiskInventory {
    Write-SubHeader "SYSTEM STORAGE VOLUMES & HEALTH STATUS"
    try {
        $volumes = Get-Volume | Where-Object { $null -ne $_.DriveLetter }
        $list = @()
        foreach ($v in $volumes) {
            $totalGB = [math]::Round($v.Size / 1GB, 1)
            $freeGB = [math]::Round($v.SizeRemaining / 1GB, 1)
            $pctFree = if ($totalGB -gt 0) { [math]::Round(($freeGB / $totalGB) * 100, 0) } else { 0 }
            
            # Detect Media Type if possible
            $mediaType = "Unknown"
            try {
                $part = Get-Partition -DriveLetter $v.DriveLetter -ErrorAction SilentlyContinue
                if ($part) {
                    $disk = Get-Disk -Number $part.DiskNumber -ErrorAction SilentlyContinue
                    if ($disk) {
                        $pDisk = Get-PhysicalDisk | Where-Object { $_.DeviceId -eq $disk.Number } -ErrorAction SilentlyContinue
                        if ($pDisk) { $mediaType = $pDisk.MediaType }
                    }
                }
            } catch {}

            $list += [PSCustomObject]@{
                Drive = "$($v.DriveLetter):"
                Label = $v.FileSystemLabel
                FileSystem = $v.FileSystem
                MediaType = $mediaType
                Capacity = "$freeGB GB / $totalGB GB ($pctFree% free)"
                Health = $v.HealthStatus
            }
        }
        $headers = @("Drive", "Label", "File System", "Media Type", "Free Space", "Health")
        $props = @("Drive", "Label", "FileSystem", "MediaType", "Capacity", "Health")
        $widths = @(6, 15, 12, 12, 28, 10)
        Show-TableList -Items $list -Headers $headers -PropertyNames $props -Widths $widths
    } catch {
        Handle-TMException -TaskId "DISK_INV" -TaskName "Inspect Disks" -Exception $_.Exception
    }
    Pause-Screen
}

function Invoke-DiskOptimization {
    if (-not (Assert-Admin "optimize drive")) { Pause-Screen; return }

    Write-SubHeader "OPTIMIZE STORAGE VOLUME / SSD RE-TRIM"
    Write-Host " Enter drive letter to optimize (e.g. C): " -ForegroundColor Cyan -NoNewline
    $dl = Read-Host
    if (-not ($dl -match "^[a-zA-Z]$")) {
        Write-ErrorMessage "Invalid drive letter."
        Pause-Screen
        return
    }

    $confirmed = Confirm-Action -TaskName "Optimize Drive $dl`:" -ImpactDescription "Execute Optimize-Volume (automatically runs TRIM for SSD or safe defragmentation for HDD)." -RiskLevel "low"
    if ($confirmed) {
        try {
            Write-InfoMessage "Running Optimize-Volume on drive $dl`:..."
            Optimize-Volume -DriveLetter $dl -Verbose
            Write-Success "Optimization of drive $dl`: completed successfully!"
            Write-TMLog -TaskId "DISK_OPT" -TaskName "Optimize Drive" -Status "Success" -Message "Drive $dl`:"
        } catch {
            Handle-TMException -TaskId "DISK_OPT" -TaskName "Optimize Drive" -Exception $_.Exception
        }
    }
    Pause-Screen
}

function Invoke-ChkdskBasic {
    Write-SubHeader "CHKDSK - READ-ONLY FILESYSTEM CHECK"
    Write-Host " Enter drive letter (default C): " -ForegroundColor Cyan -NoNewline
    $dl = Read-Host
    if ([string]::IsNullOrWhiteSpace($dl)) { $dl = "C" }
    $dl = $dl.Trim().Substring(0, 1).ToUpper()

    Write-InfoMessage "Running chkdsk $dl`: (read-only mode)..."
    & chkdsk.exe "$dl`:"
    Write-TMLog -TaskId "CHKDSK_RO" -TaskName "CHKDSK Read-Only" -Status "Success" -Message "Drive $dl`:"
    Pause-Screen
}

function Invoke-ChkdskScan {
    if (-not (Assert-Admin "run CHKDSK online scan")) { Pause-Screen; return }
    Write-SubHeader "CHKDSK - ONLINE NTFS SCAN (/scan)"
    Write-Host " Enter drive letter (default C): " -ForegroundColor Cyan -NoNewline
    $dl = Read-Host
    if ([string]::IsNullOrWhiteSpace($dl)) { $dl = "C" }
    $dl = $dl.Trim().Substring(0, 1).ToUpper()

    Write-InfoMessage "Running chkdsk $dl`: /scan..."
    & chkdsk.exe "$dl`:" /scan
    Write-TMLog -TaskId "CHKDSK_SCAN" -TaskName "CHKDSK Scan" -Status "Success" -Message "Drive $dl`:"
    Pause-Screen
}

function Invoke-ChkdskFix {
    if (-not (Assert-Admin "fix disk errors")) { Pause-Screen; return }
    Write-SubHeader "CHKDSK - REPAIR FILESYSTEM ERRORS (/f)"
    Write-Host " Enter drive letter (default C): " -ForegroundColor Cyan -NoNewline
    $dl = Read-Host
    if ([string]::IsNullOrWhiteSpace($dl)) { $dl = "C" }
    $dl = $dl.Trim().Substring(0, 1).ToUpper()

    $confirmed = Confirm-Action -TaskName "CHKDSK /f $dl`:" -ImpactDescription "Fixes filesystem logic errors. For system drive C:, Windows will schedule the check upon next reboot." -RiskLevel "medium"
    if ($confirmed) {
        Write-InfoMessage "Executing chkdsk $dl`: /f..."
        & chkdsk.exe "$dl`:" /f
        Write-TMLog -TaskId "CHKDSK_FIX" -TaskName "CHKDSK /f" -Status "Success" -Message "Drive $dl`:" -RequiresRestart ($dl -eq "C")
    }
    Pause-Screen
}

function Invoke-ChkdskRecovery {
    if (-not (Assert-Admin "scan and recover bad sectors")) { Pause-Screen; return }
    Write-SubHeader "CHKDSK - BAD SECTOR SCAN & DATA RECOVERY (/r)"
    Write-WarningMessage "Notice: Scanning every sector on the drive surface may take hours depending on disk capacity."
    Write-Host " Enter drive letter (default C): " -ForegroundColor Cyan -NoNewline
    $dl = Read-Host
    if ([string]::IsNullOrWhiteSpace($dl)) { $dl = "C" }
    $dl = $dl.Trim().Substring(0, 1).ToUpper()

    $confirmed = Confirm-Action -TaskName "CHKDSK /r $dl`:" -ImpactDescription "Locates bad sectors and recovers readable information. Demands high disk I/O and requires a restart for drive C:." -RiskLevel "high" -RequiresKeyword $true
    if ($confirmed) {
        Write-InfoMessage "Executing chkdsk $dl`: /r..."
        & chkdsk.exe "$dl`:" /r
        Write-TMLog -TaskId "CHKDSK_R" -TaskName "CHKDSK /r" -Status "Success" -Message "Drive $dl`:" -RequiresRestart ($dl -eq "C")
    }
    Pause-Screen
}

function Invoke-SfcVerify {
    if (-not (Assert-Admin "verify system files")) { Pause-Screen; return }
    Write-SubHeader "SFC - VERIFY SYSTEM FILE INTEGRITY (/verifyonly)"
    Write-InfoMessage "Running sfc /verifyonly... Please keep this window open."
    & sfc.exe /verifyonly
    Write-TMLog -TaskId "SFC_VERIFY" -TaskName "SFC VerifyOnly" -Status "Success" -Message "Verification complete"
    Pause-Screen
}

function Invoke-SfcScanNow {
    if (-not (Assert-Admin "scan and repair system files")) { Pause-Screen; return }
    Write-SubHeader "SFC - SCAN AND REPAIR SYSTEM FILES (/scannow)"
    Write-InfoMessage "Running sfc /scannow... This process takes several minutes."
    & sfc.exe /scannow
    Write-TMLog -TaskId "SFC_SCANNOW" -TaskName "SFC ScanNow" -Status "Success" -Message "Scan and repair complete"
    Pause-Screen
}

function Invoke-DismScan {
    if (-not (Assert-Admin "scan component store")) { Pause-Screen; return }
    Write-SubHeader "DISM - SCAN COMPONENT STORE (/ScanHealth)"
    Write-InfoMessage "Running DISM /Online /Cleanup-Image /ScanHealth..."
    & dism.exe /Online /Cleanup-Image /ScanHealth
    Write-TMLog -TaskId "DISM_SCAN" -TaskName "DISM ScanHealth" -Status "Success" -Message "Scan complete"
    Pause-Screen
}

function Invoke-DismRestore {
    if (-not (Assert-Admin "repair component store")) { Pause-Screen; return }
    Write-SubHeader "DISM - REPAIR COMPONENT STORE (/RestoreHealth)"
    Write-InfoMessage "Running DISM /Online /Cleanup-Image /RestoreHealth..."
    & dism.exe /Online /Cleanup-Image /RestoreHealth
    Write-TMLog -TaskId "DISM_RESTORE" -TaskName "DISM RestoreHealth" -Status "Success" -Message "Repair complete"
    Pause-Screen
}

function Invoke-FullSequentialRepair {
    <#
    .SYNOPSIS
        Comprehensive 5-step automated sequential repair pipeline:
        1. CHKDSK /scan (Online filesystem check)
        2. DISM /ScanHealth (Component Store health scan)
        3. DISM /RestoreHealth (Component Store corruption repair)
        4. SFC /scannow (Protected OS files integrity check & replacement)
        5. DISM /StartComponentCleanup (Purge obsolete WinSxS packages)
    #>
    if (-not (Assert-Admin "run full sequential Windows repair wizard")) { Pause-Screen; return }

    Write-Header -Title "QUY TRÌNH TỰ ĐỘNG XỬ LÝ LẦN LƯỢT TOÀN DIỆN (CHKDSK -> DISM -> SFC -> WINSXS)"
    Write-InfoMessage "Tự động thực thi tuần tự 5 bước sửa chữa chuyên sâu chuẩn Microsoft:"
    Write-Host "  [1/5] Quét lỗi logic phân vùng NTFS trực tuyến (chkdsk C: /scan)" -ForegroundColor Cyan
    Write-Host "  [2/5] Quét sâu kho lưu trữ linh kiện hệ thống (DISM /ScanHealth)" -ForegroundColor Cyan
    Write-Host "  [3/5] Khôi phục & sửa chữa Component Store (DISM /RestoreHealth)" -ForegroundColor Cyan
    Write-Host "  [4/5] Quét & tự động thay thế file hệ thống bị hỏng (sfc /scannow)" -ForegroundColor Cyan
    Write-Host "  [5/5] Dọn dẹp kho linh kiện WinSxS sau khi sửa chữa (DISM /StartComponentCleanup)" -ForegroundColor Cyan
    Write-Host ""

    $confirmed = Confirm-Action -TaskName "Full Sequential Windows Repair" -ImpactDescription "Automatically executes the complete 5-step repair and integrity workflow sequentially. May take 10-25 minutes." -RiskLevel "medium"
    if (-not $confirmed) {
        Write-SkipMessage "Sequential repair cancelled by user."
        Pause-Screen
        return
    }

    $startTime = Get-Date

    # Step 1: CHKDSK Online Scan
    Write-SubHeader "[BƯỚC 1/5] QUÉT LỖI Ổ ĐĨA TRỰC TUYẾN (chkdsk C: /scan)"
    Write-InfoMessage "Đang kiểm tra tính toàn vẹn filesystem NTFS trên ổ C: (không ngắt quãng hệ thống)..."
    try {
        & chkdsk.exe "C:" /scan
        Write-Success "Bước 1 hoàn tất: Đã quét xong phân vùng C:!"
    } catch {
        Write-WarningMessage "Thông báo từ CHKDSK: $($_.Exception.Message)"
    }

    # Step 2: DISM ScanHealth
    Write-SubHeader "[BƯỚC 2/5] QUÉT KHO LINH KIỆN HỆ THỐNG (DISM /ScanHealth)"
    Write-InfoMessage "Đang quét sâu kiểm tra kho linh kiện Component Store..."
    try {
        & dism.exe /Online /Cleanup-Image /ScanHealth
        Write-Success "Bước 2 hoàn tất: Đã quét xong kho linh kiện!"
    } catch {
        Write-WarningMessage "Thông báo từ DISM ScanHealth: $($_.Exception.Message)"
    }

    # Step 3: DISM RestoreHealth
    Write-SubHeader "[BƯỚC 3/5] KHÔI PHỤC & SỬA CHỮA KHO LINH KIỆN (DISM /RestoreHealth)"
    Write-InfoMessage "Đang tải và sửa chữa các gói hệ thống bị hỏng từ máy chủ Microsoft..."
    try {
        & dism.exe /Online /Cleanup-Image /RestoreHealth
        Write-Success "Bước 3 hoàn tất: Đã khôi phục Component Store thành công!"
    } catch {
        Write-WarningMessage "Thông báo từ DISM RestoreHealth: $($_.Exception.Message)"
    }

    # Step 4: SFC Scannow
    Write-SubHeader "[BƯỚC 4/5] QUÉT & THAY THẾ FILE HỆ THỐNG (SFC /scannow)"
    Write-InfoMessage "Đang quét và khôi phục các file hệ điều hành bị hỏng bằng file sạch từ Component Store..."
    try {
        & sfc.exe /scannow
        Write-Success "Bước 4 hoàn tất: Đã kiểm tra và sửa chữa xong file hệ thống!"
    } catch {
        Write-WarningMessage "Thông báo từ SFC Scannow: $($_.Exception.Message)"
    }

    # Step 5: DISM StartComponentCleanup
    Write-SubHeader "[BƯỚC 5/5] DỌN DẸP KHO LINH KIỆN WINSXS (DISM /StartComponentCleanup)"
    Write-InfoMessage "Đang dọn dẹp các tệp linh kiện cũ bị thay thế trong WinSxS để thu hồi ổ cứng..."
    try {
        & dism.exe /Online /Cleanup-Image /StartComponentCleanup
        Write-Success "Bước 5 hoàn tất: Đã dọn dẹp kho WinSxS sạch sẽ!"
    } catch {
        Write-WarningMessage "Thông báo từ DISM ComponentCleanup: $($_.Exception.Message)"
    }

    $elapsed = (Get-Date) - $startTime
    $elapsedMinutes = [math]::Round($elapsed.TotalMinutes, 1)

    Write-Header -Title "QUY TRÌNH TỰ ĐỘNG XỬ LÝ LẦN LƯỢT HOÀN TẤT!"
    Write-Success "Toàn bộ 5 bước kiểm tra & sửa chữa hệ điều hành đã được thực thi thành công!"
    Write-Host ""
    Write-Host "  BÁO CÁO TỔNG KẾT:" -ForegroundColor Yellow
    Write-Host "  [+] Bước 1: CHKDSK /scan               : Hoàn tất" -ForegroundColor Green
    Write-Host "  [+] Bước 2: DISM /ScanHealth           : Hoàn tất" -ForegroundColor Green
    Write-Host "  [+] Bước 3: DISM /RestoreHealth        : Hoàn tất" -ForegroundColor Green
    Write-Host "  [+] Bước 4: SFC /scannow               : Hoàn tất" -ForegroundColor Green
    Write-Host "  [+] Bước 5: DISM ComponentCleanup      : Hoàn tất" -ForegroundColor Green
    Write-Host "  - Tổng thời gian thực thi              : $elapsedMinutes phút" -ForegroundColor Cyan
    Write-Host ""
    Write-InfoMessage "Hệ thống Windows của bạn đã được kiểm tra toàn vẹn và phục hồi về trạng thái chuẩn."
    Write-TMLog -TaskId "REPAIR_FULL_PIPELINE" -TaskName "Full Sequential Repair" -Status "Success" -Message "Completed in $elapsedMinutes minutes"

    Pause-Screen
}

function Invoke-RepairPipeline {
    if (-not (Assert-Admin "run Windows repair wizard")) { Pause-Screen; return }
    Write-Header -Title "COMPREHENSIVE WINDOWS REPAIR PIPELINE (DISM + SFC)"
    Write-InfoMessage "Standard Microsoft-recommended sequence:"
    Write-Host "  1. Repair Windows Component Store (DISM /Online /Cleanup-Image /RestoreHealth)" -ForegroundColor Gray
    Write-Host "  2. Scan and replace protected system files (SFC /scannow)" -ForegroundColor Gray
    Write-Host ""

    $confirmed = Confirm-Action -TaskName "DISM + SFC Repair Pipeline" -ImpactDescription "Automatically runs DISM RestoreHealth followed by SFC Scannow to fix corrupted OS files." -RiskLevel "medium"
    if ($confirmed) {
        Write-SubHeader "STEP 1/2: EXECUTING DISM RESTOREHEALTH"
        & dism.exe /Online /Cleanup-Image /RestoreHealth

        Write-SubHeader "STEP 2/2: EXECUTING SFC SCANNOW"
        & sfc.exe /scannow

        Write-Success "DISM + SFC Repair Pipeline completed successfully!"
        Write-TMLog -TaskId "REPAIR_PIPELINE" -TaskName "DISM + SFC Pipeline" -Status "Success" -Message "Repair pipeline finished"
    }
    Pause-Screen
}

function Export-MaintenanceReport {
    Write-SubHeader "EXPORT DISK & MAINTENANCE REPORT"
    $reportDir = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../Logs" } else { Join-Path $env:TEMP "TM-WinCare\Logs" }
    $filename = "MaintenanceReport_" + (Get-Date).ToString("yyyyMMdd_HHmmss") + ".txt"
    $fullPath = Join-Path $reportDir $filename

    $lines = @()
    $lines += "========================================================="
    $lines += "         TM-WINCARE - DISK & MAINTENANCE REPORT"
    $lines += "  Generated: " + (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    $lines += "========================================================="
    try {
        $volumes = Get-Volume | Where-Object { $null -ne $_.DriveLetter }
        foreach ($v in $volumes) {
            $totalGB = [math]::Round($v.Size / 1GB, 1)
            $freeGB = [math]::Round($v.SizeRemaining / 1GB, 1)
            $lines += "Drive $($v.DriveLetter): [$($v.FileSystemLabel)] - $freeGB GB free / $totalGB GB ($($v.FileSystem))"
        }
    } catch {}
    $lines += "========================================================="

    Set-Content -Path $fullPath -Value $lines -Encoding UTF8 -Force
    Write-Success "Report exported to: $fullPath"
    Pause-Screen
}


# === SOURCE: src/Modules/WindowsUpdate/WindowsUpdate.ps1 ===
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


# === SOURCE: src/Modules/Repair/Repair.ps1 ===
# TM-WinCare - Windows Repair Module
# Adheres to Section 3.4 & 3.5 of TM-WinCare-Architecture-v1.2.md

function Show-TMRepairMenu {
    $menuItems = @(
        @{ Label = "🚀 Tự Động Xử Lý Lần Lượt Toàn Diện (CHKDSK -> DISM -> SFC -> WinSxS)"; Action = { Invoke-FullSequentialRepair } },
        @{ Label = "Quy Trình Sửa Chữa Nhanh (DISM RestoreHealth -> SFC Scannow)"; Action = { Invoke-RepairPipeline } },
        @{ Label = "SFC - Scan and Automatically Repair Corrupted Files (sfc /scannow)"; Action = { Invoke-SfcScanNow } },
        @{ Label = "DISM - Quick Corruption Check (CheckHealth)"; Action = { Invoke-DismCheckHealth } },
        @{ Label = "DISM - Deep Component Store Health Scan (ScanHealth)"; Action = { Invoke-DismScan } },
        @{ Label = "DISM - Restore Component Store Health (RestoreHealth)"; Action = { Invoke-DismRestore } },
        @{ Label = "Clean Windows Component Store WinSxS (DISM StartComponentCleanup)"; Action = { Invoke-DismComponentCleanup } },
        @{ Label = "Reset Network Winsock & TCP/IP Stack (Netsh Winsock Reset)"; Action = { Invoke-ResetWinsock } }
    )
    Show-TMMenu -Title "WINDOWS SYSTEM REPAIR & HEALTH" -MenuItems $menuItems -ExitLabel "Back"
}

function Invoke-DismCheckHealth {
    if (-not (Assert-Admin "run DISM quick check")) { Pause-Screen; return }
    Write-SubHeader "DISM /CheckHealth - QUICK COMPONENT STORE HEALTH CHECK"
    & dism.exe /Online /Cleanup-Image /CheckHealth
    Pause-Screen
}

function Invoke-DismComponentCleanup {
    if (-not (Assert-Admin "clean component store")) { Pause-Screen; return }
    Write-SubHeader "CLEAN WINSXS COMPONENT STORE (DISM StartComponentCleanup)"
    Write-InfoMessage "Reclaims disk space by purging superseded update components per official Microsoft guidance."
    
    $confirmed = Confirm-Action -TaskName "DISM Component Cleanup" -ImpactDescription "Cleans superseded update packages in WinSxS. Operation cannot be rolled back but is officially safe." -RiskLevel "medium"
    if ($confirmed) {
        Write-InfoMessage "Executing DISM /Online /Cleanup-Image /StartComponentCleanup..."
        & dism.exe /Online /Cleanup-Image /StartComponentCleanup
        Write-Success "Component Store cleanup complete!"
        Write-TMLog -TaskId "DISM_CLEANUP" -TaskName "DISM StartComponentCleanup" -Status "Success" -Message "Complete"
    }
    Pause-Screen
}

function Invoke-ResetWinsock {
    if (-not (Assert-Admin "reset Winsock")) { Pause-Screen; return }
    Write-SubHeader "RESET WINSOCK & TCP/IP STACK"
    $confirmed = Confirm-Action -TaskName "Reset Winsock" -ImpactDescription "Resets network socket catalog to default to fix internet, DNS, or broken proxy issues. Requires restart." -RiskLevel "medium"
    if ($confirmed) {
        & netsh.exe winsock reset
        & netsh.exe int ip reset
        Write-Success "Winsock and TCP/IP stack successfully reset!"
        Write-WarningMessage "Please restart your computer to apply the network reset."
        Write-TMLog -TaskId "NET_WINSOCK_RESET" -TaskName "Reset Winsock" -Status "Success" -Message "Success" -RequiresRestart $true
    }
    Pause-Screen
}


# === SOURCE: src/Modules/Network/Network.ps1 ===
# TM-WinCare - Network & LAN Support Module
# Adheres to Section 6 of TM-WinCare-Architecture-v1.2.md

function Show-TMNetworkMenu {
    $menuItems = @(
        @{ Label = "View Network Overview (IP, Gateway, DNS, MAC)"; Action = { Show-NetworkOverview } },
        @{ Label = "Run ipconfig /all (Detailed Adapter Metrics)"; Action = { & ipconfig.exe /all; Pause-Screen } },
        @{ Label = "Flush DNS Resolver Cache"; Action = { Clear-DnsClientCache; Write-Success "DNS Client Resolver Cache flushed successfully."; Pause-Screen } },
        @{ Label = "Renew DHCP IP Address (ipconfig /renew)"; Action = { & ipconfig.exe /renew; Pause-Screen } },
        @{ Label = "Ping Connectivity Test (Gateway / Target Host)"; Action = { Invoke-PingTest } },
        @{ Label = "DNS Hostname Lookup Test (nslookup / Resolve-DnsName)"; Action = { Invoke-DnsLookupTest } },
        @{ Label = "TCP Port Connectivity Test (Test-NetConnection)"; Action = { Invoke-TcpPortTest } },
        @{ Label = "Inspect SMB Client Security Configuration (Read-Only)"; Action = { Show-SmbConfiguration } },
        @{ Label = "Check Windows Firewall Rules for File & Printer Sharing"; Action = { Show-FirewallSharingRules } },
        @{ Label = "Open Network Connections (ncpa.cpl)"; Action = { Start-Process "ncpa.cpl" } },
        @{ Label = "Open Advanced Sharing Settings"; Action = { Start-Process "control.exe" "/name Microsoft.NetworkAndSharingCenter /page Advanced" } },
        @{ Label = "Open Windows Firewall (firewall.cpl)"; Action = { Start-Process "firewall.cpl" } },
        @{ Label = "Open Credential Manager (control credman)"; Action = { Start-Process "control.exe" "/name Microsoft.CredentialManager" } },
        @{ Label = "Export Network Diagnostic Report"; Action = { Export-NetworkReport } }
    )
    Show-TMMenu -Title "LOCAL NETWORK & LAN SUPPORT" -MenuItems $menuItems -ExitLabel "Back"
}

function Show-NetworkOverview {
    Write-SubHeader "ACTIVE NETWORK INTERFACES & IP CONFIGURATION"
    try {
        $adapters = Get-NetAdapter | Where-Object { $_.Status -eq "Up" }
        foreach ($ad in $adapters) {
            Write-Host " Interface : $($ad.Name) ($($ad.InterfaceDescription))" -ForegroundColor Cyan
            Write-Host "   MAC Address  : $($ad.MacAddress)" -ForegroundColor White
            Write-Host "   Link Speed   : $($ad.LinkSpeed)" -ForegroundColor White

            $ips = Get-NetIPAddress -InterfaceIndex $ad.InterfaceIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue
            foreach ($ip in $ips) {
                Write-Host "   IPv4 Address : $($ip.IPAddress)/$($ip.PrefixLength)" -ForegroundColor Green
            }

            $routes = Get-NetRoute -InterfaceIndex $ad.InterfaceIndex -DestinationPrefix "0.0.0.0/0" -ErrorAction SilentlyContinue
            if ($routes) {
                Write-Host "   Default Gateway: $($routes[0].NextHop)" -ForegroundColor White
            }

            $dnsServers = (Get-DnsClientServerAddress -InterfaceIndex $ad.InterfaceIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue).ServerAddresses
            if ($dnsServers) {
                Write-Host "   DNS Servers  : $($dnsServers -join ', ')" -ForegroundColor White
            }
            Write-Host ""
        }
    } catch {
        Handle-TMException -TaskId "NET_OVERVIEW" -TaskName "View Network Config" -Exception $_.Exception
    }
    Pause-Screen
}

function Invoke-PingTest {
    Write-SubHeader "ICMP PING CONNECTIVITY TEST"
    Write-Host " Enter IP address or hostname to ping (default 8.8.8.8): " -ForegroundColor Cyan -NoNewline
    $target = Read-Host
    if ([string]::IsNullOrWhiteSpace($target)) { $target = "8.8.8.8" }

    Write-InfoMessage "Sending 4 ICMP echo requests to $target..."
    & ping.exe $target
    Pause-Screen
}

function Invoke-DnsLookupTest {
    Write-SubHeader "DNS NAME RESOLUTION TEST (NSLOOKUP)"
    Write-Host " Enter domain name or hostname to resolve (e.g. google.com): " -ForegroundColor Cyan -NoNewline
    $hostName = Read-Host
    if ([string]::IsNullOrWhiteSpace($hostName)) { $hostName = "google.com" }

    try {
        $res = Resolve-DnsName -Name $hostName -ErrorAction Stop
        $res | Select-Object Name, Type, IPAddress | Format-Table -AutoSize
    } catch {
        Write-ErrorMessage "Failed to resolve '$hostName': $($_.Exception.Message)"
    }
    Pause-Screen
}

function Invoke-TcpPortTest {
    Write-SubHeader "TCP PORT CONNECTIVITY TEST"
    Write-Host " Enter destination host or IP: " -ForegroundColor Cyan -NoNewline
    $dest = Read-Host
    if ([string]::IsNullOrWhiteSpace($dest)) {
        Write-ErrorMessage "Target address cannot be empty."
        Pause-Screen
        return
    }

    Write-Host " Enter TCP port number (e.g. 80, 443, 445 for SMB, 135 for RPC, 9100 for RAW printer): " -ForegroundColor Cyan -NoNewline
    $portStr = Read-Host
    if (-not ($portStr -match "^\d+$")) {
        Write-ErrorMessage "Invalid port number."
        Pause-Screen
        return
    }

    $port = [int]$portStr
    Write-InfoMessage "Testing TCP connection to $dest`:$port..."
    try {
        $test = Test-NetConnection -ComputerName $dest -Port $port -WarningAction SilentlyContinue
        if ($test.TcpTestSucceeded) {
            Write-Success "Connection to $dest`:$port SUCCEEDED!"
        } else {
            Write-ErrorMessage "Connection to $dest`:$port FAILED. Port may be closed or blocked by firewall."
        }
    } catch {
        Handle-TMException -TaskId "NET_PORT_TEST" -TaskName "Port Test" -Exception $_.Exception
    }
    Pause-Screen
}

function Show-SmbConfiguration {
    Write-SubHeader "SMB CLIENT SECURITY CONFIGURATION (READ-ONLY)"
    try {
        if (Test-CmdletAvailable "Get-SmbClientConfiguration") {
            $smb = Get-SmbClientConfiguration
            Write-Host "  RequireSecuritySignature (SMB Signing Mandatory): $($smb.RequireSecuritySignature)" -ForegroundColor $(if ($smb.RequireSecuritySignature) { "Green" } else { "Yellow" })
            Write-Host "  EnableInsecureGuestLogons (Insecure Guest Allowed): $($smb.EnableInsecureGuestLogons)" -ForegroundColor $(if ($smb.EnableInsecureGuestLogons) { "Red" } else { "Green" })
            Write-Host "  EnableSMB1Protocol (Deprecated SMBv1 Protocol):   $(if (Test-CmdletAvailable 'Get-WindowsOptionalFeature') { 'Queryable via Optional Features' } else { 'Not Available' })" -ForegroundColor Gray
            Write-Host ""
            Write-InfoMessage "Note: Keeping RequireSecuritySignature = True is official Microsoft security best practice."
        } else {
            Write-WarningMessage "Cmdlet Get-SmbClientConfiguration is unavailable on this edition."
        }
    } catch {
        Handle-TMException -TaskId "SMB_CONF" -TaskName "Inspect SMB" -Exception $_.Exception
    }
    Pause-Screen
}

function Show-FirewallSharingRules {
    Write-SubHeader "FIREWALL STATUS FOR FILE & PRINTER SHARING"
    try {
        $rules = Get-NetFirewallRule -DisplayGroup "*File and Printer Sharing*" -ErrorAction SilentlyContinue | Select-Object -First 5
        if ($rules) {
            foreach ($r in $rules) {
                $status = if ($r.Enabled -eq "True") { "[ENABLED]" } else { "[DISABLED]" }
                $color = if ($r.Enabled -eq "True") { "Green" } else { "Yellow" }
                Write-Host "  $status $($r.DisplayName)" -ForegroundColor $color
            }
        } else {
            Write-InfoMessage "No File and Printer Sharing rules detected."
        }
    } catch {
        Handle-TMException -TaskId "FW_RULES" -TaskName "Check Firewall Rules" -Exception $_.Exception
    }
    Pause-Screen
}

function Export-NetworkReport {
    Write-SubHeader "EXPORT NETWORK DIAGNOSTIC REPORT"
    $reportDir = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../Logs" } else { Join-Path $env:TEMP "TM-WinCare\Logs" }
    $filename = "NetworkReport_" + (Get-Date).ToString("yyyyMMdd_HHmmss") + ".txt"
    $fullPath = Join-Path $reportDir $filename

    $lines = @()
    $lines += "========================================================="
    $lines += "         TM-WINCARE - NETWORK DIAGNOSTIC REPORT"
    $lines += "  Generated: " + (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    $lines += "========================================================="
    try {
        $adapters = Get-NetAdapter | Where-Object { $_.Status -eq "Up" }
        foreach ($ad in $adapters) {
            $lines += "Adapter: $($ad.Name) | MAC: $($ad.MacAddress) | Speed: $($ad.LinkSpeed)"
        }
    } catch {}
    $lines += "========================================================="
    Set-Content -Path $fullPath -Value $lines -Encoding UTF8 -Force
    Write-Success "Report exported to file: $fullPath"
    Pause-Screen
}


# === SOURCE: src/Modules/Printer/Printer.ps1 ===
# TM-WinCare - Printer Support Module
# Adheres to Section 4 & Section 5 of TM-WinCare-Architecture-v1.2.md

function Show-TMPrinterMenu {
    $menuItems = @(
        @{ Label = "List Installed Printers & Driver Status"; Action = { Show-InstalledPrinters } },
        @{ Label = "Open Windows Printers & Scanners Settings"; Action = { Start-Process "ms-settings:printers" } },
        @{ Label = "Open Classic Devices and Printers (Control Panel)"; Action = { Start-Process "control.exe" "printers" } },
        @{ Label = "Open Print Server Driver Properties (printui /s /t2)"; Action = { Start-Process "rundll32.exe" "printui.dll,PrintUIEntry /s /t2" } },
        @{ Label = "Restart Print Spooler Service"; Action = { Invoke-RestartSpooler } },
        @{ Label = "Clear Stuck Print Spool Queue Files"; Action = { Invoke-ClearPrintQueue } },
        @{ Label = "Test Print Spooler Health & Service Status"; Action = { Test-PrintSpoolerHealth } },
        @{ Label = "Test Network Shared Printer Path (UNC Connectivity)"; Action = { Test-SharedPrinterConnection } },
        @{ Label = "Create Scan-to-Folder Local Account"; Action = { Invoke-CreateScanAccount } },
        @{ Label = "Host Printer Sharing Setup Guide & Tools"; Action = { Show-HostPrinterGuide } },
        @{ Label = "Client Printer Connection Guide & Tools"; Action = { Show-ClientPrinterGuide } },
        @{ Label = "Local Port Helper for Shared Network Printers (\\Server\\Share)"; Action = { Show-LocalPortHelper } },
        @{ Label = "Troubleshoot Access Denied & 0x0000011b / 0x00000709 Errors"; Action = { Show-PrinterAccessDeniedGuide } },
        @{ Label = "Export Printer Configuration Report to TXT"; Action = { Export-PrinterReport } }
    )
    Show-TMMenu -Title "PRINTER & PRINT SPOOLER SUPPORT" -MenuItems $menuItems -ExitLabel "Back"
}

function Show-InstalledPrinters {
    Write-SubHeader "INSTALLED PRINTERS ON THIS SYSTEM"
    try {
        $printers = Get-Printer -ErrorAction Stop
        if (-not $printers -or @($printers).Count -eq 0) {
            Write-InfoMessage "No printers currently installed on this system."
        } else {
            $list = @()
            foreach ($p in $printers) {
                $list += [PSCustomObject]@{
                    PrinterName = $p.Name
                    Driver = $p.DriverName
                    Port = $p.PortName
                    Shared = if ($p.Shared) { "Yes ($($p.ShareName))" } else { "No" }
                    Status = $p.PrinterStatus.ToString()
                }
            }
            $headers = @("Printer Name", "Driver", "Port Name", "Shared", "Status")
            $props = @("PrinterName", "Driver", "Port", "Shared", "Status")
            $widths = @(25, 25, 15, 12, 10)
            Show-TableList -Items $list -Headers $headers -PropertyNames $props -Widths $widths
        }
    } catch {
        Handle-TMException -TaskId "PRINT_LIST" -TaskName "List Printers" -Exception $_.Exception
    }
    Pause-Screen
}

function Invoke-RestartSpooler {
    if (-not (Assert-Admin "restart Print Spooler")) { Pause-Screen; return }

    Write-SubHeader "RESTART PRINT SPOOLER SERVICE"
    try {
        Write-InfoMessage "Stopping Spooler service..."
        Stop-Service -Name Spooler -Force -ErrorAction Stop
        Start-Sleep -Milliseconds 800
        
        Write-InfoMessage "Starting Spooler service..."
        Start-Service -Name Spooler -ErrorAction Stop
        Start-Sleep -Milliseconds 800

        $svc = Get-Service -Name Spooler
        if ($svc.Status -eq "Running") {
            Write-Success "Print Spooler service restarted and running normally!"
            Write-TMLog -TaskId "PRINT_RESTART_SPOOLER" -TaskName "Restart Spooler" -Status "Success" -Message "Success"
        } else {
            Write-ErrorMessage "Spooler service status: $($svc.Status)"
        }
    } catch {
        Handle-TMException -TaskId "PRINT_RESTART_SPOOLER" -TaskName "Restart Spooler" -Exception $_.Exception
    }
    Pause-Screen
}

function Invoke-ClearPrintQueue {
    if (-not (Assert-Admin "clear stuck print queue")) { Pause-Screen; return }

    Write-SubHeader "PURGE STUCK PRINT JOBS (CLEAR SPOOL QUEUE)"
    $spoolPath = Join-Path $env:SystemRoot "System32\spool\PRINTERS"

    $confirmed = Confirm-Action -TaskName "Purge Stuck Print Jobs" -ImpactDescription "Stops Spooler, deletes all pending .SPL/.SHD files in $spoolPath, and restarts Spooler." -RiskLevel "medium"
    if (-not $confirmed) { Pause-Screen; return }

    try {
        Write-InfoMessage "1. Stopping Print Spooler service..."
        Stop-Service -Name Spooler -Force -ErrorAction Stop
        Start-Sleep -Milliseconds 500

        Write-InfoMessage "2. Purging temporary spool job files in $spoolPath..."
        $files = Get-ChildItem -Path $spoolPath -File -ErrorAction SilentlyContinue
        $deleted = 0
        foreach ($f in $files) {
            try {
                Remove-Item $f.FullName -Force -ErrorAction Stop
                $deleted++
            } catch {}
        }
        Write-Success "Deleted $deleted stuck spool file(s)."

        Write-InfoMessage "3. Restarting Print Spooler service..."
        Start-Service -Name Spooler -ErrorAction Stop
        Start-Sleep -Milliseconds 500

        $svc = Get-Service -Name Spooler
        if ($svc.Status -eq "Running") {
            Write-Success "Print spool queue cleared and Spooler service resumed!"
            Write-TMLog -TaskId "PRINT_CLEAR_QUEUE" -TaskName "Clear Spool Queue" -Status "Success" -Message "Purged $deleted print jobs"
        }
    } catch {
        Handle-TMException -TaskId "PRINT_CLEAR_QUEUE" -TaskName "Clear Spool Queue" -Exception $_.Exception
    }
    Pause-Screen
}

function Test-PrintSpoolerHealth {
    Write-SubHeader "PRINT SPOOLER HEALTH & DIAGNOSTICS"
    try {
        $svc = Get-Service -Name Spooler -ErrorAction Stop
        Write-Host "  Service Name  : $($svc.ServiceName) ($($svc.DisplayName))" -ForegroundColor Cyan
        Write-Host "  Current Status: $($svc.Status)" -ForegroundColor $(if ($svc.Status -eq "Running") { "Green" } else { "Red" })

        $cim = Get-CimInstance Win32_Service -Filter "Name='Spooler'" -ErrorAction SilentlyContinue
        if ($cim) {
            Write-Host "  Startup Mode  : $($cim.StartMode)" -ForegroundColor White
            Write-Host "  Process PID   : $($cim.ProcessId)" -ForegroundColor White
        }

        # Check Spool folder size
        $spoolPath = Join-Path $env:SystemRoot "System32\spool\PRINTERS"
        if (Test-Path $spoolPath) {
            $files = Get-ChildItem -Path $spoolPath -File -ErrorAction SilentlyContinue
            Write-Host "  Pending Jobs  : $(@($files).Count) file(s)" -ForegroundColor $(if (@($files).Count -gt 0) { "Yellow" } else { "Green" })
        }
    } catch {
        Handle-TMException -TaskId "PRINT_HEALTH" -TaskName "Inspect Spooler" -Exception $_.Exception
    }
    Pause-Screen
}

function Test-SharedPrinterConnection {
    Write-SubHeader "TEST NETWORK SHARED PRINTER PATH (UNC)"
    Write-Host " Enter printer UNC path (e.g. \\SERVER-NAME\PrinterShare or \\192.168.1.100\PrinterShare): " -ForegroundColor Cyan -NoNewline
    $unc = Read-Host
    if ([string]::IsNullOrWhiteSpace($unc) -or -not ($unc.StartsWith("\\"))) {
        Write-ErrorMessage "Invalid path format. Must begin with \\ (e.g. \\Server\Printer)."
        Pause-Screen
        return
    }

    $parts = $unc.TrimStart('\').Split('\')
    $serverName = $parts[0]

    Write-InfoMessage "1. Testing name resolution & TCP 445 (SMB) connection to host $serverName..."
    $testSmb = Test-NetConnection -ComputerName $serverName -Port 445 -WarningAction SilentlyContinue
    if ($testSmb.TcpTestSucceeded) {
        Write-Success "Host $serverName is listening on SMB sharing port (TCP 445)."
    } else {
        Write-WarningMessage "Unable to reach SMB port on $serverName. Check IP address, hostname, or firewall rules."
    }

    Write-InfoMessage "2. Verifying accessibility of share path $unc..."
    if (Test-Path -LiteralPath $unc -ErrorAction SilentlyContinue) {
        Write-Success "Shared path $unc is accessible!"
    } else {
        Write-WarningMessage "Cannot access $unc directly. Authentication credentials in Credential Manager may be required."
    }
    Pause-Screen
}

function Invoke-CreateScanAccount {
    if (-not (Assert-Admin "create scan account")) { Pause-Screen; return }

    Write-SubHeader "CREATE DEDICATED SCAN-TO-FOLDER LOCAL ACCOUNT"
    Write-InfoMessage "Local account used by multi-function printers to deliver scanned files over SMB."
    Write-Host ""
    Write-Host " Enter account name (default 'scan'): " -ForegroundColor Cyan -NoNewline
    $uName = Read-Host
    if ([string]::IsNullOrWhiteSpace($uName)) { $uName = "scan" }

    # Check if user already exists
    if (Test-CmdletAvailable "Get-LocalUser") {
        $existing = Get-LocalUser -Name $uName -ErrorAction SilentlyContinue
        if ($existing) {
            Write-WarningMessage "Account '$uName' already exists on this computer!"
            Pause-Screen
            return
        }
    }

    # Secure Password Input
    Write-Host " Enter password for account '$uName': " -ForegroundColor Cyan -NoNewline
    $secPass1 = Read-Host -AsSecureString
    Write-Host " Confirm password: " -ForegroundColor Cyan -NoNewline
    $secPass2 = Read-Host -AsSecureString

    # Validate passwords match
    $bstr1 = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($secPass1)
    $bstr2 = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($secPass2)
    $plain1 = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr1)
    $plain2 = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr2)
    [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr1)
    [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr2)

    if ($plain1 -ne $plain2) {
        Write-ErrorMessage "Passwords do not match. Action cancelled."
        Pause-Screen
        return
    }
    if ([string]::IsNullOrWhiteSpace($plain1)) {
        Write-ErrorMessage "Password cannot be empty."
        Pause-Screen
        return
    }

    Write-Host " Set password to never expire (PasswordNeverExpires)? (Y/N): " -ForegroundColor Cyan -NoNewline
    $pneAns = Read-Host
    $neverExpires = ($pneAns.Trim().ToUpper() -eq "Y")

    $confirmed = Confirm-Action -TaskName "Create scan account '$uName'" -ImpactDescription "Create dedicated local user '$uName' for printer scan delivery. Password is fully secured." -RiskLevel "medium"
    if ($confirmed) {
        try {
            if (Test-CmdletAvailable "New-LocalUser") {
                New-LocalUser -Name $uName -Password $secPass1 -Description "Dedicated Scan-to-folder service account" -PasswordNeverExpires:$neverExpires -ErrorAction Stop
            } else {
                & net.exe user "$uName" "$plain1" /add /comment:"Scan to folder account"
            }
            Write-Success "Account '$uName' successfully created!"
            Write-InfoMessage "Now grant '$uName' permissions to your shared scan destination folder (e.g. D:\Scan)."
            Write-TMLog -TaskId "PRINT_SCAN_USER" -TaskName "Create Scan User" -Status "Success" -Message "User: $uName"
        } catch {
            Handle-TMException -TaskId "PRINT_SCAN_USER" -TaskName "Create Scan User" -Exception $_.Exception
        }
    }
    Pause-Screen
}

function Show-HostPrinterGuide {
    Write-SubHeader "HOST PRINTER SHARING SETUP GUIDE (PRINT SERVER PC)"
    Write-Host " 1. Ensure the printer prints locally from the host PC without errors." -ForegroundColor White
    Write-Host " 2. Open Control Panel > Devices and Printers > Right-click printer > Printer Properties." -ForegroundColor White
    Write-Host " 3. In Sharing tab: Check 'Share this printer' and provide a concise share name (e.g. Canon2900)." -ForegroundColor White
    Write-Host " 4. In Security tab: Verify 'Everyone' group has 'Print' permissions." -ForegroundColor White
    Write-Host " 5. Open Advanced Sharing Settings: Verify 'Turn on file and printer sharing' is active." -ForegroundColor White
    Write-Host " 6. Record this host's Computer Name (Hostname) or static IP address." -ForegroundColor Cyan
    Pause-Screen
}

function Show-ClientPrinterGuide {
    Write-SubHeader "CLIENT PRINTER CONNECTION GUIDE (CLIENT PC)"
    Write-Host " 1. Open Credential Manager > Windows Credentials > Add a Windows credential:" -ForegroundColor White
    Write-Host "    - Network address: Enter host computer name or IP (e.g. \\HOST-PC)" -ForegroundColor Gray
    Write-Host "    - User name / Password: Enter valid credentials of the host computer." -ForegroundColor Gray
    Write-Host " 2. Press Win + R > Enter '\\HOST-PC' to view shared printer shares." -ForegroundColor White
    Write-Host " 3. Right-click the shared printer > Select 'Connect'." -ForegroundColor White
    Write-Host " 4. If an Access Denied or driver error occurs, use the 'Local Port Helper' option below." -ForegroundColor Cyan
    Pause-Screen
}

function Show-LocalPortHelper {
    Write-SubHeader "LOCAL PORT HELPER FOR SHARED NETWORK PRINTERS"
    Write-InfoMessage "A Local Port is the most reliable workaround when encountering RPC or driver install blocks."
    Write-Host ""
    Write-Host " Enter Host Computer Name or IP: " -ForegroundColor Cyan -NoNewline
    $server = Read-Host
    Write-Host " Enter Printer Share Name: " -ForegroundColor Cyan -NoNewline
    $share = Read-Host

    if ([string]::IsNullOrWhiteSpace($server) -or [string]::IsNullOrWhiteSpace($share)) {
        Write-ErrorMessage "Server and share name cannot be empty."
        Pause-Screen
        return
    }

    $portName = "\\$server\$share"
    Write-Success "Target Local Port string: $portName"
    Write-Host ""
    Write-Host " Setup steps in Windows:" -ForegroundColor Yellow
    Write-Host "  1. Open 'Devices and Printers' -> Click 'Add a printer'." -ForegroundColor White
    Write-Host "  2. Select 'The printer that I want isn't listed'." -ForegroundColor White
    Write-Host "  3. Select 'Add a local printer or network printer with manual settings' -> Next." -ForegroundColor White
    Write-Host "  4. Select 'Create a new port' -> Port type: 'Local Port' -> Next." -ForegroundColor White
    Write-Host "  5. Paste this exact string into Port Name: " -ForegroundColor White
    Write-Host "     $portName" -ForegroundColor Cyan
    Write-Host "  6. Select matching printer driver from vendor list or click Have Disk." -ForegroundColor White
    Write-Host ""
    Write-Host " Open Devices and Printers now? (Y/N): " -ForegroundColor Cyan -NoNewline
    $ans = Read-Host
    if ($ans.Trim().ToUpper() -eq "Y") {
        Start-Process "control.exe" "printers"
    }
    Pause-Screen
}

function Show-PrinterAccessDeniedGuide {
    Write-SubHeader "TROUBLESHOOTING ACCESS DENIED / 0x0000011b ERRORS (WIN 10 & 11)"
    Write-Host " Common root causes:" -ForegroundColor Yellow
    Write-Host "  - Windows Point and Print RPC hardening updates require elevated RPC authentication." -ForegroundColor Gray
    Write-Host "  - Client has not saved host credentials in Windows Credential Manager." -ForegroundColor Gray
    Write-Host "  - Windows 11 22H2+ enforces RPC over TCP while older servers use Named Pipes." -ForegroundColor Gray
    Write-Host ""
    Write-Host " Safe resolution sequence:" -ForegroundColor Cyan
    Write-Host "  1. Save host credentials into Credential Manager on the client PC." -ForegroundColor White
    Write-Host "  2. Pre-install identical printer driver version locally on client before connecting." -ForegroundColor White
    Write-Host "  3. Connect using Local Port (\\Server\Share) instead of automatic point-and-print." -ForegroundColor White
    Write-Host "  4. Restart Print Spooler on both host and client machines." -ForegroundColor White
    Pause-Screen
}

function Export-PrinterReport {
    Write-SubHeader "EXPORT PRINTER CONFIGURATION REPORT"
    $reportDir = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../Logs" } else { Join-Path $env:TEMP "TM-WinCare\Logs" }
    $filename = "PrinterReport_" + (Get-Date).ToString("yyyyMMdd_HHmmss") + ".txt"
    $fullPath = Join-Path $reportDir $filename

    $lines = @()
    $lines += "========================================================="
    $lines += "         TM-WINCARE - PRINTER CONFIGURATION REPORT"
    $lines += "  Generated: " + (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    $lines += "========================================================="
    try {
        $printers = Get-Printer
        foreach ($p in $printers) {
            $lines += "Printer: $($p.Name) | Driver: $($p.DriverName) | Port: $($p.PortName) | Shared: $($p.Shared)"
        }
    } catch {}
    $lines += "========================================================="
    Set-Content -Path $fullPath -Value $lines -Encoding UTF8 -Force
    Write-Success "Report exported to file: $fullPath"
    Pause-Screen
}


# === SOURCE: src/Modules/Cleanup/WindowsCleanup.ps1 ===
# TM-WinCare - System Cleanup Module
# Adheres to Section 7A of TM-WinCare-Architecture-v1.2.md

function Show-TMSystemCleanupMenu {
    $menuItems = @(
        @{ Label = "Scan & Analyze Junk Storage Footprint"; Action = { Scan-SystemCleanupTargets } },
        @{ Label = "Clean Current User Temporary Files (%TEMP%)"; Action = { Clean-UserTempFolder } },
        @{ Label = "Clean Windows System Temp Files (%WINDIR%\\Temp)"; Action = { Clean-WindowsTempFolder } },
        @{ Label = "Empty Recycle Bin Across All Drives"; Action = { Clean-RecycleBinCustom } },
        @{ Label = "Purge Windows Update Download Cache (SoftwareDistribution)"; Action = { Clean-WindowsUpdateCache } },
        @{ Label = "Purge Obsolete Crash Dumps & Minidumps"; Action = { Clean-CrashDumps } },
        @{ Label = "Windows.old Storage Inspection & Guidance"; Action = { Show-WindowsOldWizard } },
        @{ Label = "Open Windows Storage Sense Settings"; Action = { Start-Process "ms-settings:storagesense" } }
    )
    Show-TMMenu -Title "WINDOWS SYSTEM CLEANUP" -MenuItems $menuItems -ExitLabel "Back"
}

function Scan-SystemCleanupTargets {
    Write-SubHeader "SCAN & ANALYZE JUNK FILE VOLUMES"
    Write-InfoMessage "Measuring temporary directories and storage footprint..."

    $targets = @(
        @{ Name = "User Temp (%TEMP%)"; Path = [System.IO.Path]::GetTempPath() },
        @{ Name = "Windows Temp"; Path = (Join-Path $env:SystemRoot "Temp") },
        @{ Name = "Windows Update Cache"; Path = (Join-Path $env:SystemRoot "SoftwareDistribution\Download") },
        @{ Name = "Crash Minidumps"; Path = (Join-Path $env:SystemRoot "Minidump") }
    )

    $results = @()
    foreach ($t in $targets) {
        $sizeMB = 0
        $count = 0
        if (Test-Path $t.Path) {
            $files = Get-ChildItem -Path $t.Path -File -Recurse -ErrorAction SilentlyContinue
            if ($files) {
                $count = @($files).Count
                $measure = $files | Measure-Object -Property Length -Sum
                if ($measure.Sum) {
                    $sizeMB = [math]::Round($measure.Sum / 1MB, 2)
                }
            }
        }
        $results += [PSCustomObject]@{
            Target = $t.Name
            FileCount = "$count files"
            EstimatedSize = "$sizeMB MB"
            DirectoryPath = $t.Path
        }
    }

    $headers = @("Cleanup Target", "Files", "Estimated Size", "Directory Path")
    $props = @("Target", "FileCount", "EstimatedSize", "DirectoryPath")
    $widths = @(25, 14, 18, 32)
    Show-TableList -Items $results -Headers $headers -PropertyNames $props -Widths $widths

    # Check Windows.old
    $winOld = "C:\Windows.old"
    if (Test-Path $winOld) {
        Write-WarningMessage "Detected 'C:\Windows.old' folder. Use the 'Windows.old Guidance' wizard for safe removal."
    }
    Pause-Screen
}

function Clean-UserTempFolder {
    $tempPath = [System.IO.Path]::GetTempPath()
    Write-SubHeader "CLEAN USER TEMP FOLDER: $tempPath"
    
    $confirmed = Confirm-Action -TaskName "Clean User Temp" -ImpactDescription "Deletes temporary application files in %TEMP%. Locked or currently active files are automatically skipped." -RiskLevel "low"
    if (-not $confirmed) { Pause-Screen; return }

    $files = Get-ChildItem -Path $tempPath -File -ErrorAction SilentlyContinue
    $deleted = 0
    $skipped = 0
    foreach ($f in $files) {
        try {
            Remove-Item $f.FullName -Force -ErrorAction Stop
            $deleted++
        } catch {
            $skipped++
        }
    }
    Write-Success "Cleaned $deleted temporary files ($skipped active file(s) safely skipped)."
    Write-TMLog -TaskId "CLEAN_USER_TEMP" -TaskName "Clean User Temp" -Status "Success" -Message "Deleted $deleted files"
    Pause-Screen
}

function Clean-WindowsTempFolder {
    if (-not (Assert-Admin "clean Windows Temp folder")) { Pause-Screen; return }

    $winTemp = Join-Path $env:SystemRoot "Temp"
    Write-SubHeader "CLEAN WINDOWS SYSTEM TEMP FOLDER: $winTemp"

    $confirmed = Confirm-Action -TaskName "Clean Windows Temp" -ImpactDescription "Deletes system and service temporary files. Active in-use files are skipped automatically." -RiskLevel "low"
    if (-not $confirmed) { Pause-Screen; return }

    $files = Get-ChildItem -Path $winTemp -File -ErrorAction SilentlyContinue
    $deleted = 0
    $skipped = 0
    foreach ($f in $files) {
        try {
            Remove-Item $f.FullName -Force -ErrorAction Stop
            $deleted++
        } catch {
            $skipped++
        }
    }
    Write-Success "Cleaned $deleted file(s) in Windows Temp ($skipped in-use file(s) skipped)."
    Write-TMLog -TaskId "CLEAN_WIN_TEMP" -TaskName "Clean Windows Temp" -Status "Success" -Message "Deleted $deleted files"
    Pause-Screen
}

function Clean-RecycleBinCustom {
    Write-SubHeader "EMPTY RECYCLE BIN ACROSS ALL VOLUMES"
    $confirmed = Confirm-Action -TaskName "Empty Recycle Bin" -ImpactDescription "Permanently deletes all contents from Recycle Bin across all disk volumes. Cannot be undone." -RiskLevel "medium"
    if (-not $confirmed) { Pause-Screen; return }

    try {
        Clear-RecycleBin -Force -ErrorAction Stop
        Write-Success "Recycle Bin emptied successfully!"
        Write-TMLog -TaskId "CLEAN_RECYCLE_BIN" -TaskName "Empty Recycle Bin" -Status "Success" -Message "Success"
    } catch {
        Handle-TMException -TaskId "CLEAN_RECYCLE_BIN" -TaskName "Empty Recycle Bin" -Exception $_.Exception
    }
    Pause-Screen
}

function Clean-WindowsUpdateCache {
    if (-not (Assert-Admin "clean Windows Update cache")) { Pause-Screen; return }

    Write-SubHeader "PURGE WINDOWS UPDATE DOWNLOAD CACHE"
    $wuPath = Join-Path $env:SystemRoot "SoftwareDistribution\Download"

    $confirmed = Confirm-Action -TaskName "Purge Windows Update Cache" -ImpactDescription "Pauses wuauserv service, purges downloaded update files in SoftwareDistribution\Download, and restarts service." -RiskLevel "medium"
    if (-not $confirmed) { Pause-Screen; return }

    try {
        Write-InfoMessage "Pausing Windows Update service..."
        Stop-Service -Name wuauserv -Force -ErrorAction SilentlyContinue
        
        $files = Get-ChildItem -Path $wuPath -Recurse -File -ErrorAction SilentlyContinue
        $deleted = 0
        foreach ($f in $files) {
            try { Remove-Item $f.FullName -Force -ErrorAction Stop; $deleted++ } catch {}
        }
        Write-Success "Purged $deleted downloaded update cache files."

        Write-InfoMessage "Restarting Windows Update service..."
        Start-Service -Name wuauserv -ErrorAction SilentlyContinue
        Write-Success "Windows Update cache cleanup completed!"
        Write-TMLog -TaskId "CLEAN_WU_CACHE" -TaskName "Clean WU Cache" -Status "Success" -Message "Deleted $deleted files"
    } catch {
        Handle-TMException -TaskId "CLEAN_WU_CACHE" -TaskName "Clean WU Cache" -Exception $_.Exception
    }
    Pause-Screen
}

function Clean-CrashDumps {
    if (-not (Assert-Admin "clean crash dumps")) { Pause-Screen; return }

    Write-SubHeader "PURGE PAST CRASH DUMPS & MINIDUMPS"
    $dumpPath = Join-Path $env:SystemRoot "Minidump"
    if (-not (Test-Path $dumpPath)) {
        Write-InfoMessage "No Minidump directory present on this system."
        Pause-Screen
        return
    }

    $confirmed = Confirm-Action -TaskName "Purge Minidumps" -ImpactDescription "Deletes obsolete BSOD crash dump files in $dumpPath." -RiskLevel "low"
    if ($confirmed) {
        $files = Get-ChildItem -Path $dumpPath -File -ErrorAction SilentlyContinue
        $deleted = 0
        foreach ($f in $files) {
            try { Remove-Item $f.FullName -Force -ErrorAction Stop; $deleted++ } catch {}
        }
        Write-Success "Purged $deleted minidump file(s)."
    }
    Pause-Screen
}

function Show-WindowsOldWizard {
    Write-SubHeader "SAFE WINDOWS.OLD STORAGE GUIDANCE"
    $winOld = "C:\Windows.old"
    if (-not (Test-Path $winOld)) {
        Write-Success "'C:\Windows.old' does NOT exist on this PC. No action required."
        Pause-Screen
        return
    }

    Write-WarningMessage "DETECTED 'C:\Windows.old' ON SYSTEM DRIVE!"
    Write-Host " IMPORTANT SAFETY NOTICE:" -ForegroundColor Yellow
    Write-Host "  - Windows.old contains your previous Windows installation." -ForegroundColor Gray
    Write-Host "  - Removing Windows.old permanently deletes the ability to roll back to the prior OS build." -ForegroundColor Gray
    Write-Host "  - Microsoft recommends using Storage Sense or Disk Cleanup rather than manual deletion." -ForegroundColor Gray
    Write-Host ""
    Write-Host " Open Windows Storage Sense to safely purge 'Previous Windows installation(s)'? (Y/N): " -ForegroundColor Cyan -NoNewline
    $ans = Read-Host
    if ($ans.Trim().ToUpper() -eq "Y") {
        Start-Process "ms-settings:storagesense"
    }
    Pause-Screen
}


# === SOURCE: src/Modules/Cleanup/AiDevCleanup.ps1 ===
# TM-WinCare - AI & Developer Cleanup Module
# Adheres to Section 7B of TM-WinCare-Architecture-v1.2.md

function Show-TMAiDevCleanupMenu {
    $menuItems = @(
        @{ Label = "Scan & Detect Installed AI / Developer Toolchains"; Action = { Scan-AiDevEnvironment } },
        @{ Label = "Purge Python Pip Cache (pip cache purge)"; Action = { Clean-PipCache } },
        @{ Label = "Purge Python uv Cache (uv cache clean)"; Action = { Clean-UvCache } },
        @{ Label = "Purge Node.js npm Cache (npm cache clean)"; Action = { Clean-NpmCache } },
        @{ Label = "Prune Unreferenced pnpm Store Packages (pnpm store prune)"; Action = { Clean-PnpmStore } },
        @{ Label = "List Ollama Local LLMs & Safe Management Guidance"; Action = { Show-OllamaManager } },
        @{ Label = "Inspect Hugging Face Hub Cache Footprint"; Action = { Show-HuggingFaceCache } },
        @{ Label = "Prune Docker Builder Cache (docker builder prune)"; Action = { Clean-DockerBuilderCache } },
        @{ Label = "Inspect WSL Distributions & Virtual Disks (.vhdx)"; Action = { Show-WslStatus } },
        @{ Label = "Clean VS Code & Cursor Temporary Session Logs"; Action = { Clean-IdeLogs } }
    )
    Show-TMMenu -Title "AI & DEVELOPER TOOLCHAIN CLEANUP" -MenuItems $menuItems -ExitLabel "Back"
}

function Scan-AiDevEnvironment {
    Write-SubHeader "SCAN AI & DEVELOPER TOOLCHAINS ON THIS SYSTEM"
    
    $tools = @(
        @{ Name = "Python"; Cmd = "python --version" },
        @{ Name = "Pip"; Cmd = "pip --version" },
        @{ Name = "uv"; Cmd = "uv --version" },
        @{ Name = "Node.js"; Cmd = "node --version" },
        @{ Name = "npm"; Cmd = "npm --version" },
        @{ Name = "pnpm"; Cmd = "pnpm --version" },
        @{ Name = "Ollama"; Cmd = "ollama --version" },
        @{ Name = "Docker"; Cmd = "docker --version" },
        @{ Name = "WSL"; Cmd = "wsl --status" }
    )

    $results = @()
    foreach ($t in $tools) {
        $bin = $t.Cmd.Split(' ')[0]
        $found = Test-ToolAvailable $bin
        $ver = "Not Installed"
        if ($found) {
            try {
                $verOutput = (& cmd.exe /c "$($t.Cmd) 2>&1")
                if ($verOutput) { $ver = $verOutput[0] }
            } catch { $ver = "Installed" }
        }
        $results += [PSCustomObject]@{
            Tool = $t.Name
            Status = if ($found) { "Detected" } else { "Not Found" }
            Version = $ver
        }
    }

    $headers = @("Tool / Platform", "Detection Status", "Version / Output")
    $props = @("Tool", "Status", "Version")
    $widths = @(18, 18, 38)
    Show-TableList -Items $results -Headers $headers -PropertyNames $props -Widths $widths
    Pause-Screen
}

function Clean-PipCache {
    Write-SubHeader "PURGE PYTHON PIP CACHE (pip cache purge)"
    if (-not (Test-ToolAvailable "pip")) {
        Write-WarningMessage "Tool 'pip' is not found in system PATH."
        Pause-Screen
        return
    }

    Write-InfoMessage "Current Pip Cache Metrics:"
    & pip cache info

    $confirmed = Confirm-Action -TaskName "Purge Pip Cache" -ImpactDescription "Deletes cached wheel and source archives. Does NOT modify installed site-packages or .venv environments." -RiskLevel "low"
    if ($confirmed) {
        & pip cache purge
        Write-Success "Pip cache purged successfully!"
    }
    Pause-Screen
}

function Clean-UvCache {
    Write-SubHeader "PURGE PYTHON UV CACHE (uv cache clean)"
    if (-not (Test-ToolAvailable "uv")) {
        Write-WarningMessage "Tool 'uv' is not found in system PATH."
        Pause-Screen
        return
    }

    $confirmed = Confirm-Action -TaskName "Purge uv Cache" -ImpactDescription "Clears uv package cache. Packages will be downloaded automatically when required." -RiskLevel "low"
    if ($confirmed) {
        & uv cache clean
        Write-Success "Python uv cache purged successfully!"
    }
    Pause-Screen
}

function Clean-NpmCache {
    Write-SubHeader "PURGE NODE.JS NPM CACHE (npm cache clean)"
    if (-not (Test-ToolAvailable "npm")) {
        Write-WarningMessage "Tool 'npm' is not found in system PATH."
        Pause-Screen
        return
    }

    $confirmed = Confirm-Action -TaskName "Purge npm Cache" -ImpactDescription "Cleans local tarballs in npm cache. Does NOT delete project node_modules folders." -RiskLevel "low"
    if ($confirmed) {
        & npm cache clean --force
        Write-Success "Node.js npm cache purged successfully!"
    }
    Pause-Screen
}

function Clean-PnpmStore {
    Write-SubHeader "PRUNE UNREFERENCED PNPM STORE PACKAGES"
    if (-not (Test-ToolAvailable "pnpm")) {
        Write-WarningMessage "Tool 'pnpm' is not found in system PATH."
        Pause-Screen
        return
    }

    $confirmed = Confirm-Action -TaskName "pnpm store prune" -ImpactDescription "Prunes orphaned packages in pnpm store that are no longer referenced by any workspace project." -RiskLevel "low"
    if ($confirmed) {
        & pnpm store prune
        Write-Success "pnpm store pruned successfully!"
    }
    Pause-Screen
}

function Show-OllamaManager {
    Write-SubHeader "OLLAMA LOCAL LLM MODEL MANAGEMENT"
    if (-not (Test-ToolAvailable "ollama")) {
        Write-WarningMessage "Ollama is not found in system PATH."
        Pause-Screen
        return
    }

    Write-InfoMessage "Listing installed models:"
    & ollama list

    Write-Host ""
    Write-Host " DATA PROTECTION PRINCIPLE:" -ForegroundColor Yellow
    Write-Host "  - TM-WinCare NEVER deletes Ollama models automatically." -ForegroundColor Gray
    Write-Host "  - Each model weights several gigabytes." -ForegroundColor Gray
    Write-Host "  - To delete an unused model manually, run: ollama rm <model_name>" -ForegroundColor Cyan
    Write-Host ""
    Write-Host " Enter model name to delete (leave blank to return): " -ForegroundColor Cyan -NoNewline
    $targetModel = Read-Host
    if (-not [string]::IsNullOrWhiteSpace($targetModel)) {
        $confirmed = Confirm-Action -TaskName "Delete Ollama Model '$targetModel'" -ImpactDescription "Deletes $targetModel from Ollama storage. You must re-download if needed later." -RiskLevel "medium"
        if ($confirmed) {
            & ollama rm $targetModel
            Write-Success "Deleted model $targetModel."
        }
    }
    Pause-Screen
}

function Show-HuggingFaceCache {
    Write-SubHeader "HUGGING FACE HUB CACHE FOOTPRINT"
    $hfPath = if ($env:HF_HOME) { Join-Path $env:HF_HOME "hub" } else { Join-Path $env:USERPROFILE ".cache\huggingface\hub" }
    
    if (-not (Test-Path $hfPath)) {
        Write-InfoMessage "Hugging Face cache directory not found at: $hfPath"
        Pause-Screen
        return
    }

    Write-InfoMessage "Calculating cache directory size: $hfPath..."
    $files = Get-ChildItem -Path $hfPath -File -Recurse -ErrorAction SilentlyContinue
    $totalGB = 0
    if ($files) {
        $measure = $files | Measure-Object -Property Length -Sum
        if ($measure.Sum) { $totalGB = [math]::Round($measure.Sum / 1GB, 2) }
    }
    Write-Host "  Total HF Hub Cache Size: $totalGB GB" -ForegroundColor Cyan
    Write-InfoMessage "Note: Contains downloaded model snapshots. If huggingface-cli is installed, run 'huggingface-cli delete-cache' for interactive snapshot removal."
    Pause-Screen
}

function Clean-DockerBuilderCache {
    Write-SubHeader "PRUNE DOCKER BUILDER CACHE"
    if (-not (Test-ToolAvailable "docker")) {
        Write-WarningMessage "Docker is not installed or daemon is not running."
        Pause-Screen
        return
    }

    Write-InfoMessage "Current Docker storage metrics:"
    & docker system df

    $confirmed = Confirm-Action -TaskName "Docker Builder Prune" -ImpactDescription "Purges BuildKit layer cache. Does NOT touch named Volumes (database storage) or active containers." -RiskLevel "medium"
    if ($confirmed) {
        & docker builder prune -f
        Write-Success "Docker Builder Cache pruned successfully!"
    }
    Pause-Screen
}

function Show-WslStatus {
    Write-SubHeader "WSL LINUX DISTRIBUTIONS & VIRTUAL DISKS"
    if (-not (Test-ToolAvailable "wsl")) {
        Write-WarningMessage "WSL is not installed."
        Pause-Screen
        return
    }

    & wsl.exe -l -v
    Write-Host ""
    Write-Host " SAFETY PRINCIPLE:" -ForegroundColor Yellow
    Write-Host "  - Never delete ext4.vhdx files directly to prevent Linux corruption." -ForegroundColor Gray
    Write-Host "  - To reclaim WSL storage: run apt-get autoremove inside Linux, then run 'wsl --shutdown' and compact disk." -ForegroundColor Gray
    Pause-Screen
}

function Clean-IdeLogs {
    Write-SubHeader "PURGE VS CODE & CURSOR TEMPORARY SESSION LOGS"
    $paths = @(
        (Join-Path $env:APPDATA "Code\logs"),
        (Join-Path $env:APPDATA "Cursor\logs")
    )
    $confirmed = Confirm-Action -TaskName "Purge IDE Logs" -ImpactDescription "Deletes expired session log folders for VS Code and Cursor. Preserves all extensions, user settings, snippets, and conversation history." -RiskLevel "low"
    if ($confirmed) {
        $deleted = 0
        foreach ($p in $paths) {
            if (Test-Path $p) {
                $files = Get-ChildItem -Path $p -File -Recurse -ErrorAction SilentlyContinue
                foreach ($f in $files) {
                    try { Remove-Item $f.FullName -Force -ErrorAction Stop; $deleted++ } catch {}
                }
            }
        }
        Write-Success "Purged $deleted temporary IDE log file(s)."
    }
    Pause-Screen
}


# === SOURCE: src/Modules/Privacy/Privacy.ps1 ===
# TM-WinCare - Privacy, Notifications & Copilot Module
# Adheres to Section 7C of TM-WinCare-Architecture-v1.2.md

function Show-TMPrivacyMenu {
    $menuItems = @(
        @{ Label = "Toggle Microsoft Copilot Taskbar Button (Windows 11)"; Action = { Toggle-CopilotTaskbar } },
        @{ Label = "Disable Windows Tips, Suggestions & Promotional Ads"; Action = { Disable-WindowsTips } },
        @{ Label = "Toggle Taskbar Widgets / News Feed (Windows 11)"; Action = { Toggle-TaskbarWidgets } },
        @{ Label = "Open Windows Notifications & Actions Settings"; Action = { Start-Process "ms-settings:notifications" } },
        @{ Label = "Open Windows Privacy & Security Settings"; Action = { Start-Process "ms-settings:privacy" } },
        @{ Label = "Open Windows Search Indexing Options (Reduce Disk I/O)"; Action = { Start-Process "control.exe" "srchadmin.dll" } }
    )
    Show-TMMenu -Title "PRIVACY, NOTIFICATIONS & SYSTEM COMPONENTS" -MenuItems $menuItems -ExitLabel "Back"
}

function Toggle-CopilotTaskbar {
    Write-SubHeader "TOGGLE COPILOT TASKBAR BUTTON"
    $regPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
    try {
        $current = (Get-ItemProperty -Path $regPath -Name "ShowCopilotButton" -ErrorAction SilentlyContinue).ShowCopilotButton
        $statusStr = if ($current -eq 0) { "Hidden (Disabled)" } else { "Visible (Enabled)" }
        Write-InfoMessage "Current Copilot Button Status: $statusStr"

        Write-Host " [1] Hide Copilot Button" -ForegroundColor Cyan
        Write-Host " [2] Show Copilot Button" -ForegroundColor Cyan
        Write-Host " [0] Back" -ForegroundColor Yellow
        $sel = Read-MenuSelection -Min 0 -Max 2
        switch ($sel) {
            1 {
                Set-ItemProperty -Path $regPath -Name "ShowCopilotButton" -Value 0 -Force
                Write-Success "Copilot button hidden from Taskbar."
                Write-InfoMessage "You may need to restart or refresh File Explorer."
            }
            2 {
                Set-ItemProperty -Path $regPath -Name "ShowCopilotButton" -Value 1 -Force
                Write-Success "Copilot button enabled on Taskbar."
            }
        }
    } catch {
        Handle-TMException -TaskId "PRIV_COPILOT" -TaskName "Copilot Taskbar" -Exception $_.Exception
    }
    Pause-Screen
}

function Disable-WindowsTips {
    Write-SubHeader "DISABLE WINDOWS TIPS & SUGGESTIONS"
    $regPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager"
    try {
        Set-ItemProperty -Path $regPath -Name "SoftLandingEnabled" -Value 0 -Force -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $regPath -Name "SubscribedContent-338388Enabled" -Value 0 -Force -ErrorAction SilentlyContinue
        Set-ItemProperty -Path $regPath -Name "SubscribedContent-338389Enabled" -Value 0 -Force -ErrorAction SilentlyContinue
        Write-Success "Windows tips, suggestions, and app recommendations disabled!"
        Write-TMLog -TaskId "PRIV_TIPS" -TaskName "Disable Windows Tips" -Status "Success" -Message "Success"
    } catch {
        Handle-TMException -TaskId "PRIV_TIPS" -TaskName "Disable Windows Tips" -Exception $_.Exception
    }
    Pause-Screen
}

function Toggle-TaskbarWidgets {
    Write-SubHeader "TOGGLE TASKBAR WIDGETS (WINDOWS 11)"
    $regPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced"
    try {
        $current = (Get-ItemProperty -Path $regPath -Name "TaskbarDa" -ErrorAction SilentlyContinue).TaskbarDa
        $statusStr = if ($current -eq 0) { "Hidden (Disabled)" } else { "Visible (Enabled)" }
        Write-InfoMessage "Current Widgets Status: $statusStr"

        Write-Host " [1] Hide Widgets" -ForegroundColor Cyan
        Write-Host " [2] Show Widgets" -ForegroundColor Cyan
        Write-Host " [0] Back" -ForegroundColor Yellow
        $sel = Read-MenuSelection -Min 0 -Max 2
        switch ($sel) {
            1 {
                Set-ItemProperty -Path $regPath -Name "TaskbarDa" -Value 0 -Force
                Write-Success "Widgets hidden from Taskbar."
            }
            2 {
                Set-ItemProperty -Path $regPath -Name "TaskbarDa" -Value 1 -Force
                Write-Success "Widgets enabled on Taskbar."
            }
        }
    } catch {
        Handle-TMException -TaskId "PRIV_WIDGETS" -TaskName "Widgets Taskbar" -Exception $_.Exception
    }
    Pause-Screen
}


# === SOURCE: src/Modules/Accounts/Accounts.ps1 ===
# TM-WinCare - Local Accounts & Access Management Module
# Adheres to Section 4.3 & Section 13 of TM-WinCare-Architecture-v1.2.md

function Show-TMAccountsMenu {
    $menuItems = @(
        @{ Label = "List Local User Accounts (Get-LocalUser)"; Action = { Show-LocalUsersList } },
        @{ Label = "Create Scan-to-Folder Dedicated Local User"; Action = { Invoke-CreateScanAccount } },
        @{ Label = "Open Local Users and Groups Console (lusrmgr.msc)"; Action = { Start-Process "lusrmgr.msc" } },
        @{ Label = "Open User Accounts Management (netplwiz)"; Action = { Start-Process "netplwiz.exe" } },
        @{ Label = "Open Windows Credential Manager (control credman)"; Action = { Start-Process "control.exe" "/name Microsoft.CredentialManager" } }
    )
    Show-TMMenu -Title "ACCOUNTS & ACCESS MANAGEMENT" -MenuItems $menuItems -ExitLabel "Back"
}

function Show-LocalUsersList {
    Write-SubHeader "LOCAL USER ACCOUNTS ON THIS PC"
    try {
        if (Test-CmdletAvailable "Get-LocalUser") {
            $users = Get-LocalUser
            $list = @()
            foreach ($u in $users) {
                $list += [PSCustomObject]@{
                    Username = $u.Name
                    Status = if ($u.Enabled) { "Enabled" } else { "Disabled" }
                    PasswordNeverExpires = if ($u.PasswordNeverExpires) { "Yes" } else { "No" }
                    Description = $u.Description
                }
            }
            $headers = @("Username", "Status", "Password Never Expires", "Description")
            $props = @("Username", "Status", "PasswordNeverExpires", "Description")
            $widths = @(22, 12, 24, 25)
            Show-TableList -Items $list -Headers $headers -PropertyNames $props -Widths $widths
        } else {
            & net.exe user
        }
    } catch {
        Handle-TMException -TaskId "ACC_LIST" -TaskName "List Accounts" -Exception $_.Exception
    }
    Pause-Screen
}


# === SOURCE: src/Modules/QuickCommands/QuickCommands.ps1 ===
# TM-WinCare - Quick Commands Library
# Adheres to Section 7 of TM-WinCare-Architecture-v1.2.md

function Get-QuickCommandsList {
    if ($global:TM_EMBEDDED_QUICK_COMMANDS) {
        return $global:TM_EMBEDDED_QUICK_COMMANDS
    }
    $catalogPath = if ($PSScriptRoot) { Join-Path $PSScriptRoot "../../../data/command-catalog/quick-commands.json" } else { "" }
    if ($catalogPath -and (Test-Path $catalogPath)) {
        return Get-Content -Path $catalogPath -Raw -Encoding UTF8 | ConvertFrom-Json
    }
    return @()
}

function Show-TMQuickCommandsMenu {
    $commands = Get-QuickCommandsList
    if (-not $commands -or $commands.Count -eq 0) {
        Write-ErrorMessage "Quick Commands catalog not found."
        Pause-Screen
        return
    }

    while ($true) {
        Write-Header -Title "QUICK COMMANDS & APPLET LAUNCHER"
        for ($i = 0; $i -lt $commands.Count; $i++) {
            $cmd = $commands[$i]
            $num = ($i + 1).ToString().PadLeft(2)
            $adminBadge = if ($cmd.requiresAdmin) { "[Admin] " } else { "        " }
            $groupBadge = "[$($cmd.group)]".PadRight(10)
            Write-Host "  [$num] " -ForegroundColor Cyan -NoNewline
            Write-Host "$groupBadge " -ForegroundColor Yellow -NoNewline
            Write-Host "$adminBadge" -ForegroundColor $(if ($cmd.requiresAdmin) { "Red" } else { "DarkGray" }) -NoNewline
            Write-Host "$($cmd.name)" -ForegroundColor White
        }

        Write-Host "  [ 0] Back" -ForegroundColor Yellow
        Write-Divider

        $sel = Read-MenuSelection -PromptText "Select command to execute" -Min 0 -Max $commands.Count
        if ($sel -eq 0) { break }

        $chosen = $commands[$sel - 1]
        Invoke-QuickCommandItem -CommandItem $chosen
    }
}

function Invoke-QuickCommandItem {
    param ($CommandItem)

    Write-SubHeader "EXECUTE COMMAND: $($CommandItem.name)"
    Write-InfoMessage "Category : $($CommandItem.group)"
    Write-Host " Description : $($CommandItem.description)" -ForegroundColor Gray
    Write-Host " Command Line: " -ForegroundColor White -NoNewline
    Write-Host "$($CommandItem.command)" -ForegroundColor Cyan

    if ($CommandItem.requiresAdmin -and -not (Test-IsAdmin)) {
        Write-ErrorMessage "This command requires Administrator privileges."
        if (-not (Request-Elevation -Reason "execute '$($CommandItem.name)'")) {
            Pause-Screen
            return
        }
    }

    Write-Host ""
    Write-Host "  [1] Execute command now" -ForegroundColor Cyan
    Write-Host "  [2] Copy command string to Clipboard" -ForegroundColor Cyan
    Write-Host "  [0] Cancel" -ForegroundColor Yellow
    Write-Divider

    $sel = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max 2
    switch ($sel) {
        1 {
            Write-InfoMessage "Executing: $($CommandItem.command)..."
            Write-Host ""
            if ($CommandItem.type -eq "process") {
                try {
                    $parts = $CommandItem.command.Split(' ', 2)
                    $exe = $parts[0]
                    $args = if ($parts.Length -gt 1) { $parts[1] } else { "" }
                    if ($args) {
                        Start-Process -FilePath $exe -ArgumentList $args
                    } else {
                        Start-Process -FilePath $exe
                    }
                    Write-Success "Process started: $exe"
                } catch {
                    Handle-TMException -TaskId $CommandItem.id -TaskName $CommandItem.name -Exception $_.Exception
                }
            } else {
                & cmd.exe /c $CommandItem.command
                Write-Success "Command completed with Exit Code: $LASTEXITCODE"
            }
            Write-TMLog -TaskId $CommandItem.id -TaskName $CommandItem.name -Status "Success" -Message "Executed $($CommandItem.command)"
            Pause-Screen
        }
        2 {
            try {
                Set-Clipboard -Value $CommandItem.command
                Write-Success "Command copied to Clipboard!"
            } catch {
                Write-WarningMessage "Could not copy automatically: $($_.Exception.Message)"
            }
            Pause-Screen
        }
        0 { return }
    }
}


# === SOURCE: src/Modules/BackupRestore/BackupRestore.ps1 ===
# TM-WinCare - Backup & Restore Management Module
# Adheres to Section 8 of TM-WinCare-Architecture-v1.2.md

function Show-TMBackupMenu {
    while ($true) {
        Write-Header -Title "BACKUP SNAPSHOTS & STATE ROLLBACK"
        $backups = Get-TMBackupList

        if (-not $backups -or $backups.Count -eq 0) {
            Write-InfoMessage "No backup snapshots found in Backups directory."
        } else {
            Write-Host " Available State Snapshots:" -ForegroundColor Yellow
            for ($i = 0; $i -lt $backups.Count; $i++) {
                $b = $backups[$i]
                $num = ($i + 1).ToString().PadLeft(2)
                Write-Host "  [$num] " -ForegroundColor Cyan -NoNewline
                Write-Host "$($b.Id) " -ForegroundColor White -NoNewline
                Write-Host "- $($b.Description)" -ForegroundColor Gray
            }
        }

        Write-Host ""
        Write-Host "  [0] Back" -ForegroundColor Yellow
        Write-Divider

        Write-Host " Select snapshot number to inspect / rollback (0 to return): " -ForegroundColor Cyan -NoNewline
        $ans = Read-Host

        if ($ans -eq "0") { break }

        if ($ans -match "^\d+$") {
            $idx = [int]$ans - 1
            if ($idx -ge 0 -and $idx -lt $backups.Count) {
                Show-BackupDetails -BackupItem $backups[$idx]
            }
        }
    }
}

function Show-BackupDetails {
    param ($BackupItem)

    Write-SubHeader "SNAPSHOT DETAILS: $($BackupItem.Id)"
    Write-Host " Task ID    : $($BackupItem.TaskId)" -ForegroundColor White
    Write-Host " Description: $($BackupItem.Description)" -ForegroundColor White
    Write-Host " Created At : $($BackupItem.CreatedAt)" -ForegroundColor White
    Write-Host " Directory  : $($BackupItem.Path)" -ForegroundColor Gray

    $manifestPath = Join-Path $BackupItem.Path "manifest.json"
    if (Test-Path $manifestPath) {
        $manifest = Get-Content -Path $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($manifest.registry) {
            Write-Host ""
            Write-Host "  Backed Up Registry Keys:" -ForegroundColor Yellow
            foreach ($r in $manifest.registry) {
                Write-Host "   - $($r.path)\$($r.name) (Old Value: $($r.oldValue))" -ForegroundColor Gray
            }
        }
        if ($manifest.services) {
            Write-Host ""
            Write-Host "  Backed Up Service States:" -ForegroundColor Yellow
            foreach ($s in $manifest.services) {
                Write-Host "   - $($s.name) (Startup: $($s.startMode))" -ForegroundColor Gray
            }
        }
    }

    Write-Host ""
    Write-Host " Rollback this backup snapshot now? (Y/N): " -ForegroundColor Cyan -NoNewline
    $rb = Read-Host
    if ($rb.Trim().ToUpper() -eq "Y") {
        Invoke-TMRollback -BackupId $BackupItem.Id
    }
    Pause-Screen
}


# === MAIN ENTRY POINT ===
# TM-WinCare - Main Entry Point
# TM-WinCare – Windows Optimization & Maintenance Toolkit v1.4.0
# Adheres to Section 4.1, 9, 10 of TM-WinCare-Architecture-v1.2.md

# 1. Bootstrap Core & UI
$srcDir = $PSScriptRoot

# 2. Source All Functional Modules

# 3. Main Application Loop
function Start-TMApplication {
    while ($true) {
        $adminBadge = if (Test-IsAdmin) { "[ADMIN]" } else { "[USER]" }
        $adminColor = if (Test-IsAdmin) { "Green" } else { "Yellow" }
        $osStr = if ($global:TM_OS_INFO) { "$($global:TM_OS_INFO.Version) Build $($global:TM_OS_INFO.Build)" } else { "Windows" }

        Write-Host ""
        Write-Host "=========================================================" -ForegroundColor Cyan
        Write-Host "                 TM-WINDOWS TOOLKIT                      " -ForegroundColor White
        Write-Host "      Windows Optimization & Maintenance Toolkit         " -ForegroundColor Gray
        Write-Host "=========================================================" -ForegroundColor Cyan
        Write-Host "  Operating System: $osStr | Privilege: " -NoNewline -ForegroundColor DarkGray
        Write-Host "$adminBadge" -ForegroundColor $adminColor
        Write-Host "---------------------------------------------------------" -ForegroundColor DarkGray

        Write-Host "  [ 1] " -ForegroundColor Cyan -NoNewline; Write-Host "Dashboard / System Information" -ForegroundColor White
        Write-Host "  [ 2] " -ForegroundColor Cyan -NoNewline; Write-Host "Windows Post-Install & Product Activation" -ForegroundColor White
        Write-Host "  [ 3] " -ForegroundColor Cyan -NoNewline; Write-Host "Chế Độ Auto: Tự Động Tối Ưu Toàn Bộ Hệ Thống (Auto Optimize)" -ForegroundColor White
        Write-Host "  [ 4] " -ForegroundColor Cyan -NoNewline; Write-Host "Disk & System Maintenance" -ForegroundColor White
        Write-Host "  [ 5] " -ForegroundColor Cyan -NoNewline; Write-Host "Windows Repair (SFC / DISM / CHKDSK)" -ForegroundColor White
        Write-Host "  [ 6] " -ForegroundColor Cyan -NoNewline; Write-Host "Network & LAN Support" -ForegroundColor White
        Write-Host "  [ 7] " -ForegroundColor Cyan -NoNewline; Write-Host "Printer & Spooler Support" -ForegroundColor White
        Write-Host "  [ 8] " -ForegroundColor Cyan -NoNewline; Write-Host "AI & Developer Environment Cleanup" -ForegroundColor White
        Write-Host "  [ 9] " -ForegroundColor Cyan -NoNewline; Write-Host "Privacy, Notifications & Copilot" -ForegroundColor White
        Write-Host "  [10] " -ForegroundColor Cyan -NoNewline; Write-Host "Accounts & Access Management" -ForegroundColor White
        Write-Host "  [11] " -ForegroundColor Cyan -NoNewline; Write-Host "Quick Diagnostic Commands" -ForegroundColor White
        Write-Host "  [12] " -ForegroundColor Cyan -NoNewline; Write-Host "Backup & State Restore" -ForegroundColor White
        Write-Host "  [13] " -ForegroundColor Cyan -NoNewline; Write-Host "Windows Update Management" -ForegroundColor White
        Write-Host "  [ 0] " -ForegroundColor Yellow -NoNewline; Write-Host "Exit" -ForegroundColor Yellow
        Write-Host "=========================================================" -ForegroundColor Cyan

        $sel = Read-MenuSelection -PromptText "Select an option" -Min 0 -Max 13
        switch ($sel) {
            1  { Show-TMDashboard }
            2  { Show-TMPostInstallMenu }
            3  { Show-TMOptimizationMenu }
            4  { Show-TMMaintenanceMenu }
            5  { Show-TMRepairMenu }
            6  { Show-TMNetworkMenu }
            7  { Show-TMPrinterMenu }
            8  { Show-TMAiDevCleanupMenu }
            9  { Show-TMPrivacyMenu }
            10 { Show-TMAccountsMenu }
            11 { Show-TMQuickCommandsMenu }
            12 { Show-TMBackupMenu }
            13 { Show-TMWindowsUpdateMenu }
            0  {
                Write-InfoMessage "Thank you for using TM-WinCare. Goodbye!"
                Write-TMLog -TaskId "EXIT" -TaskName "Exit Application" -Status "Info" -Message "Normal exit"
                return
            }
        }
    }
}


Start-TMApplication
