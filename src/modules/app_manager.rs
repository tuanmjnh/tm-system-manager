//! App Manager integration layer (Phase 2).
//!
//! Bridges `tm-core`, `tm-domain`, and `tm-platform` into the desktop shell
//! without depending on GPUI or any view code.

use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tm_core::discovery::{discover, DiscoveryReport, StackSuggestion};
use tm_core::doctor::{run_doctor, CheckStatus, DoctorReport};
use tm_core::registry::{load_registry, registry_path, AppRegistry};
use tm_core::settings::{
    default_settings, load_settings, save_settings, GlobalSettings, PortConflict,
};
use tm_domain::{AppRecord, StackKind};
use tm_platform::{NativePlatform, Platform};

pub use tm_core::doctor::{Check, CheckStatus as DoctorCheckStatus};
pub use tm_core::discovery::{DiscoveryReport as AppDiscoveryReport, StackSuggestion as AppStackSuggestion};
pub use tm_core::settings::PortConflict as AppPortConflict;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceProject {
    pub name: String,
    pub path: PathBuf,
    pub stacks: Vec<StackSuggestion>,
    pub dev_command: String,
    pub build_command: String,
}

fn default_true() -> bool {
    true
}

fn default_prod_port_offset() -> u16 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppManagerWorkspaceConfig {
    /// Default folder scanned automatically for projects (e.g. `D:\Applications`).
    #[serde(default)]
    pub workspace_root: String,
    /// Default root folder where production builds are deployed (e.g. `D:\ProdApps\<app>`).
    #[serde(default)]
    pub default_prod_root: String,
    /// Run Dev / Build / Prod actions hidden with stdout/stderr written to log files.
    #[serde(default = "default_true")]
    pub hide_cmd: bool,
    /// Offset added to a project's dev port for Prod so both can run side-by-side (e.g. 3000 -> 3100).
    #[serde(default = "default_prod_port_offset")]
    pub prod_port_offset: u16,
}

impl Default for AppManagerWorkspaceConfig {
    fn default() -> Self {
        Self {
            workspace_root: String::new(),
            default_prod_root: String::new(),
            hide_cmd: true,
            prod_port_offset: default_prod_port_offset(),
        }
    }
}

pub fn effective_prod_port(dev_port: Option<u16>, offset: u16) -> Option<u16> {
    dev_port.map(|p| p.saturating_add(offset))
}

/// Extracts a port number from a script string like `"nuxt dev --port 3005"`, `"vite -p 5175"`, or `"PORT=4000 node ..."`.
pub fn parse_port_from_script(script: &str) -> Option<u16> {
    let tokens: Vec<&str> = script.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        if let Some(rest) = tok.strip_prefix("--port=").or_else(|| tok.strip_prefix("PORT=")) {
            if let Ok(p) = rest.parse::<u16>() {
                if p > 0 {
                    return Some(p);
                }
            }
        }
        if (*tok == "--port" || *tok == "-p") && i + 1 < tokens.len() {
            if let Ok(p) = tokens[i + 1].parse::<u16>() {
                if p > 0 {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Reads `scripts["dev:local"]` (falling back to `scripts["dev"]`) from `package.json` if present.
pub fn read_package_dev_script(project_dir: &Path) -> Option<(String, Option<u16>)> {
    let pkg = project_dir.join("package.json");
    let raw = std::fs::read_to_string(pkg).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let scripts = val.get("scripts")?.as_object()?;
    if let Some(local) = scripts.get("dev:local").and_then(|v| v.as_str()) {
        let port = parse_port_from_script(local);
        return Some(("npm run dev:local".to_string(), port));
    }
    if let Some(dev) = scripts.get("dev").and_then(|v| v.as_str()) {
        let port = parse_port_from_script(dev);
        return Some(("npm run dev".to_string(), port));
    }
    None
}

/// Auto-assigns unique Dev ports across all scanned projects in **2 passes**:
/// 1. Pass 1: Always honor and reserve ports declared in `package.json` `scripts["dev:local"]`
///    (or `scripts["dev"]`) first — so generic apps sorted earlier alphabetically never steal them.
/// 2. Pass 2: For apps without an explicit script port, keep their saved port if free, or bump
///    to the next free port avoiding both Dev and Prod (`+prod_offset`) collisions.
pub fn auto_assign_ports(
    projects: &[WorkspaceProject],
    configs: &mut BTreeMap<String, AppDeployConfig>,
    prod_offset: u16,
) -> usize {
    let mut used = std::collections::HashSet::<u16>::new();
    let mut updated = 0usize;

    let scanned: Vec<Option<(String, Option<u16>)>> = projects
        .iter()
        .map(|proj| read_package_dev_script(&proj.path))
        .collect();

    // Pass 1: Reserve explicit script ports (dev:local > dev) first.
    for (proj, script_info) in projects.iter().zip(scanned.iter()) {
        let Some((cmd, Some(explicit_port))) = script_info else {
            continue;
        };
        let key = proj.path.display().to_string();
        let entry = configs.entry(key).or_insert_with(|| AppDeployConfig {
            prod_dir: String::new(),
            dev_command: proj.dev_command.clone(),
            build_command: proj.build_command.clone(),
            dev_port: None,
            last_built_at: None,
        });
        entry.dev_command = cmd.clone();
        let mut candidate = *explicit_port;
        while used.contains(&candidate) || used.contains(&candidate.saturating_add(prod_offset)) {
            candidate = candidate.saturating_add(1);
        }
        used.insert(candidate);
        used.insert(candidate.saturating_add(prod_offset));
        if entry.dev_port != Some(candidate) {
            entry.dev_port = Some(candidate);
            updated += 1;
        }
    }

    // Pass 2: Assign remaining apps without explicit script ports.
    for (proj, script_info) in projects.iter().zip(scanned.iter()) {
        if matches!(script_info, Some((_, Some(_)))) {
            continue;
        }
        let key = proj.path.display().to_string();
        let entry = configs.entry(key).or_insert_with(|| AppDeployConfig {
            prod_dir: String::new(),
            dev_command: proj.dev_command.clone(),
            build_command: proj.build_command.clone(),
            dev_port: None,
            last_built_at: None,
        });
        if let Some((cmd, _)) = script_info {
            if entry.dev_command.is_empty() || entry.dev_command == "npm run dev" {
                entry.dev_command = cmd.clone();
            }
        }
        let mut candidate = entry
            .dev_port
            .or_else(|| suggested_dev_port(&proj.stacks))
            .unwrap_or(3000);
        while used.contains(&candidate) || used.contains(&candidate.saturating_add(prod_offset)) {
            candidate = candidate.saturating_add(1);
        }
        used.insert(candidate);
        used.insert(candidate.saturating_add(prod_offset));
        if entry.dev_port != Some(candidate) {
            entry.dev_port = Some(candidate);
            updated += 1;
        }
    }
    updated
}

pub fn suggested_dev_port(stacks: &[StackSuggestion]) -> Option<u16> {
    let first = stacks.first()?;
    match first.kind {
        StackKind::Nuxt | StackKind::Next | StackKind::Node => Some(3000),
        StackKind::Vite => Some(5173),
        StackKind::Rust => Some(8080),
        _ => None,
    }
}

impl AppManagerWorkspaceConfig {
    pub fn file_path(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("app-manager-workspace.json")
    }

    pub fn load(app_data_dir: Option<&Path>) -> Self {
        let Some(dir) = app_data_dir else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(Self::file_path(dir)) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(app_data_dir)
            .map_err(|e| format!("Failed to create workspace config dir: {e}"))?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize workspace config: {e}"))?;
        std::fs::write(Self::file_path(app_data_dir), json)
            .map_err(|e| format!("Failed to write workspace config: {e}"))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppDeployConfig {
    /// Separate folder where production build artifacts are placed so dev never overwrites them.
    #[serde(default, alias = "deployDir")]
    pub prod_dir: String,
    #[serde(default)]
    pub dev_command: String,
    #[serde(default)]
    pub build_command: String,
    #[serde(default)]
    pub dev_port: Option<u16>,
    #[serde(default)]
    pub last_built_at: Option<String>,
}

pub fn effective_prod_dir(
    ws: &AppManagerWorkspaceConfig,
    cfg: &AppDeployConfig,
    app_name: &str,
) -> Option<PathBuf> {
    if !cfg.prod_dir.trim().is_empty() {
        return Some(PathBuf::from(cfg.prod_dir.trim().replace('\\', "/")));
    }
    if !ws.default_prod_root.trim().is_empty() {
        return Some(
            PathBuf::from(ws.default_prod_root.trim().replace('\\', "/")).join(app_name),
        );
    }
    None
}

pub fn find_prod_executable(prod_dir: &Path) -> Option<PathBuf> {
    if !prod_dir.is_dir() {
        return None;
    }
    let mut exes: Vec<PathBuf> = std::fs::read_dir(prod_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file() && p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        })
        .collect();
    exes.sort();
    exes.into_iter().next()
}

pub fn is_prod_ready(prod_dir: &Path) -> bool {
    find_prod_executable(prod_dir).is_some()
        || prod_dir.join("index.html").is_file()
        || prod_dir.join(".output").join("server").join("index.mjs").is_file()
        || prod_dir.join(".next").is_dir()
}

pub fn open_folder(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let raw = path.display().to_string();
        let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        let normalized = stripped.replace('/', "\\");
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(format!("\"{normalized}\""))
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
}

/// Opens `http://localhost:<port>` in the system default browser.
pub fn open_localhost_port(port: u16) -> Result<(), String> {
    let url = format!("http://localhost:{port}");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd.exe")
            .args(["/C", "start", "", &url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Không mở được {url}: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
        Err("Chỉ hỗ trợ mở trình duyệt trên Windows.".into())
    }
}

/// Builds a Windows cmd prefix that sets `PORT` and `NITRO_PORT` for side-by-side Dev/Prod runs.
pub fn format_port_env_prefix(port: Option<u16>) -> String {
    match port {
        Some(p) => format!("set PORT={p} && set NITRO_PORT={p} && "),
        None => String::new(),
    }
}

/// Runs the deployed production binary/server from `prod_dir` (never from `target/`).
/// Supports Rust `*.exe`, Nuxt `.output/server/index.mjs`, Next `.next/`, and static `index.html`.
pub fn run_prod_executable(prod_dir: &Path) -> Result<String, String> {
    run_prod_executable_with_options(prod_dir, None, false, None).map(|(msg, _)| msg)
}

/// Runs a production/built artifact respecting `hide_cmd`, optional `port` (`PORT`/`NITRO_PORT`),
/// and optional `log_path` when running hidden. Returns `(message, spawned_pid)`.
pub fn run_prod_executable_with_options(
    prod_dir: &Path,
    port: Option<u16>,
    hide_cmd: bool,
    log_path: Option<&Path>,
) -> Result<(String, Option<u32>), String> {
    if let Some(exe) = find_prod_executable(prod_dir) {
        #[cfg(target_os = "windows")]
        {
            let mut cmd = std::process::Command::new(&exe);
            cmd.current_dir(prod_dir);
            if let Some(p) = port {
                cmd.env("PORT", p.to_string())
                    .env("NITRO_PORT", p.to_string());
            }
            let child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch '{}': {e}", exe.display()))?;
            return Ok((format!("Launched {}", exe.display()), Some(child.id())));
        }
        #[cfg(not(target_os = "windows"))]
        {
            return Ok((format!("Launched {}", exe.display()), None));
        }
    }
    let nuxt_entry = prod_dir.join(".output").join("server").join("index.mjs");
    if nuxt_entry.is_file() {
        let cmd = format!(
            "{}node .output/server/index.mjs",
            format_port_env_prefix(port)
        );
        let pid = if hide_cmd {
            if let Some(lp) = log_path {
                Some(spawn_hidden_to_log(prod_dir, &cmd, lp)?)
            } else {
                launch_command_in_terminal(prod_dir, "Nuxt Prod", &cmd);
                None
            }
        } else {
            launch_command_in_terminal(prod_dir, "Nuxt Prod", &cmd);
            None
        };
        let msg = match port {
            Some(p) => format!("Started Nuxt server on :{p} from {}", prod_dir.display()),
            None => format!("Started Nuxt server from {}", prod_dir.display()),
        };
        return Ok((msg, pid));
    }
    let index = prod_dir.join("index.html");
    if index.is_file() {
        open_folder(prod_dir);
        return Ok((format!("Opened {}", prod_dir.display()), None));
    }
    if prod_dir.join(".next").is_dir() {
        let cmd = format!("{}npm run start", format_port_env_prefix(port));
        let pid = if hide_cmd {
            if let Some(lp) = log_path {
                Some(spawn_hidden_to_log(prod_dir, &cmd, lp)?)
            } else {
                launch_command_in_terminal(prod_dir, "Next Prod", &cmd);
                None
            }
        } else {
            launch_command_in_terminal(prod_dir, "Next Prod", &cmd);
            None
        };
        let msg = match port {
            Some(p) => format!("Started Next server on :{p} from {}", prod_dir.display()),
            None => format!("Started Next server from {}", prod_dir.display()),
        };
        return Ok((msg, pid));
    }
    Err(format!(
        "No production build found in '{}'. Run Build & Deploy Prod first.",
        prod_dir.display()
    ))
}

/// Spawns a long-running command hidden (`CREATE_NO_WINDOW`) writing stdout+stderr to `log_path`.
/// Returns the spawned OS process ID so the user can stop it later.
pub fn spawn_hidden_to_log(workdir: &Path, command: &str, log_path: &Path) -> Result<u32, String> {
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::File::create(log_path)
        .map_err(|e| format!("Failed to create log '{}': {e}", log_path.display()))?;
    let file_err = file
        .try_clone()
        .map_err(|e| format!("Failed to clone log handle: {e}"))?;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let child = std::process::Command::new("cmd")
            .args(["/C", command])
            .current_dir(workdir)
            .stdout(file)
            .stderr(file_err)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to spawn command: {e}"))?;
        Ok(child.id())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (workdir, command, file, file_err);
        Ok(0)
    }
}

/// Terminates a spawned process and all child processes (e.g. `node` spawned by `cmd /C`).
pub fn kill_process_tree(pid: u32) -> Result<(), String> {
    if pid == 0 {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to invoke taskkill: {e}"))?;
        if !status.success() {
            return Err(format!("taskkill exited with {status}"));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
    }
    Ok(())
}

/// Checks if a build artifact already exists inside `source_root`.
pub fn has_source_build(source_root: &Path) -> bool {
    let release_dir = source_root.join("target").join("release");
    let has_exe = release_dir.is_dir()
        && std::fs::read_dir(&release_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                let p = e.path();
                p.is_file() && p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            });
    has_exe
        || source_root.join(".output").is_dir()
        || source_root.join("dist").is_dir()
        || source_root.join(".next").is_dir()
}

/// Runs only `build_command` hidden, writing output to `log_path` without copying to Prod.
pub fn build_only_logged(
    source_root: &Path,
    build_command: &str,
    log_path: &Path,
) -> Result<String, String> {
    let code = run_hidden_to_log(source_root, build_command, log_path)?;
    if code != 0 {
        return Err(format!("Build exited with code {code}. Open log to inspect."));
    }
    Ok("Build completed successfully.".into())
}

/// Runs `build_command` inside `source_root` (off UI thread) and deploys the output to `prod_dir`.
pub fn build_and_deploy_prod(
    source_root: &Path,
    prod_dir: &Path,
    build_command: &str,
) -> Result<String, String> {
    if build_command.trim().is_empty() {
        return Err("Build command is empty for this project.".into());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let output = std::process::Command::new("cmd")
            .args(["/C", build_command])
            .current_dir(source_root)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to run build command: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let tail: String = stderr
                .lines()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join(" | ");
            return Err(format!("Build failed ({}): {}", output.status, tail));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (source_root, build_command);
    }
    copy_build_to_deploy_dir(source_root, prod_dir)
}

pub fn deploy_configs_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("app-deploy-configs.json")
}

pub fn load_deploy_configs(app_data_dir: Option<&Path>) -> BTreeMap<String, AppDeployConfig> {
    let Some(dir) = app_data_dir else {
        return BTreeMap::new();
    };
    let Ok(raw) = std::fs::read_to_string(deploy_configs_path(dir)) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_deploy_configs(
    app_data_dir: &Path,
    configs: &BTreeMap<String, AppDeployConfig>,
) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir)
        .map_err(|e| format!("Failed to create deploy config dir: {e}"))?;
    let json = serde_json::to_string_pretty(configs)
        .map_err(|e| format!("Failed to serialize deploy configs: {e}"))?;
    std::fs::write(deploy_configs_path(app_data_dir), json)
        .map_err(|e| format!("Failed to write deploy configs: {e}"))
}

pub fn suggested_commands(stacks: &[StackSuggestion]) -> (String, String) {
    let Some(first) = stacks.first() else {
        return (String::new(), String::new());
    };
    match first.kind {
        StackKind::Rust => ("cargo run".into(), "cargo build --release".into()),
        StackKind::Vite | StackKind::Next | StackKind::Nuxt | StackKind::Node => {
            ("npm run dev".into(), "npm run build".into())
        }
        _ => (String::new(), String::new()),
    }
}

/// Scans `root` and its immediate child directories (like `D:\Applications\*`),
/// skipping heavy/meta directories, returning all recognized projects.
pub fn discover_workspace(root: &Path) -> Result<Vec<WorkspaceProject>, String> {
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let mut projects = Vec::new();
    if let Ok(report) = discover(root) {
        let recognized: Vec<StackSuggestion> = report
            .stacks
            .into_iter()
            .filter(|s| !matches!(s.kind, StackKind::Generic))
            .collect();
        if !recognized.is_empty() {
            let (dev_command, build_command) = suggested_commands(&recognized);
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| root.display().to_string());
            projects.push(WorkspaceProject {
                name,
                path: root.to_path_buf(),
                stacks: recognized,
                dev_command,
                build_command,
            });
        }
    }

    let entries = std::fs::read_dir(root)
        .map_err(|e| format!("Failed to read {}: {e}", root.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.')
            || matches!(
                name.as_str(),
                "node_modules" | "target" | "dist" | "build" | "$RECYCLE.BIN" | "System Volume Information"
            )
        {
            continue;
        }
        if let Ok(report) = discover(&path) {
            let recognized: Vec<StackSuggestion> = report
                .stacks
                .into_iter()
                .filter(|s| !matches!(s.kind, StackKind::Generic))
                .collect();
            if !recognized.is_empty() {
                let (dev_command, build_command) = suggested_commands(&recognized);
                projects.push(WorkspaceProject {
                    name,
                    path,
                    stacks: recognized,
                    dev_command,
                    build_command,
                });
            }
        }
    }
    projects.sort_by_key(|a| a.name.to_lowercase());
    Ok(projects)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessRunKind {
    Dev,
    BuildDeploy,
    Prod,
}

impl ProcessRunKind {
    pub const fn label(self) -> &'static str {
        match self {
            ProcessRunKind::Dev => "Dev",
            ProcessRunKind::BuildDeploy => "Build & Deploy",
            ProcessRunKind::Prod => "Prod",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessRunStatus {
    Running,
    Success,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessRunRecord {
    pub id: u64,
    pub app_name: String,
    pub app_key: String,
    pub kind: ProcessRunKind,
    pub status: ProcessRunStatus,
    pub log_path: PathBuf,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub exit_code: Option<i32>,
    pub pid: Option<u32>,
}

pub fn running_procs_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("app-running-procs.json")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildProcessInfo {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
}

/// Returns detailed info (PID, exe name, working set bytes) for `root_pid` and all descendants.
#[cfg(target_os = "windows")]
pub fn query_process_tree_details(root_pid: u32) -> Vec<ChildProcessInfo> {
    use std::collections::{HashMap, VecDeque};
    use std::ffi::c_void;

    if root_pid == 0 {
        return Vec::new();
    }

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_VM_READ: u32 = 0x0010;
    const INVALID_HANDLE: *mut c_void = -1isize as *mut c_void;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32)
            -> *mut c_void;
        fn CloseHandle(h_object: *mut c_void) -> i32;
        fn K32GetProcessMemoryInfo(
            h_process: *mut c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE || snap.is_null() {
        return Vec::new();
    }

    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut names: HashMap<u32, String> = HashMap::new();
    let mut entry = ProcessEntry32W {
        dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0u16; 260],
    };

    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            let len = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.sz_exe_file.len());
            names.insert(
                entry.th32_process_id,
                String::from_utf16_lossy(&entry.sz_exe_file[..len]),
            );
            children
                .entry(entry.th32_parent_process_id)
                .or_default()
                .push(entry.th32_process_id);
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe { CloseHandle(snap) };

    let mut queue = VecDeque::new();
    queue.push_back(root_pid);
    let mut result = Vec::new();
    while let Some(pid) = queue.pop_front() {
        let mut memory_bytes = 0u64;
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                0,
                pid,
            )
        };
        if !handle.is_null() {
            let mut counters = ProcessMemoryCounters {
                cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                page_fault_count: 0,
                peak_working_set_size: 0,
                working_set_size: 0,
                quota_peak_paged_pool_usage: 0,
                quota_paged_pool_usage: 0,
                quota_peak_non_paged_pool_usage: 0,
                quota_non_paged_pool_usage: 0,
                pagefile_usage: 0,
                peak_pagefile_usage: 0,
            };
            if unsafe { K32GetProcessMemoryInfo(handle, &mut counters, counters.cb) } != 0 {
                memory_bytes = counters.working_set_size as u64;
            }
            unsafe { CloseHandle(handle) };
        }
        if let Some(name) = names.get(&pid) {
            result.push(ChildProcessInfo {
                pid,
                name: name.clone(),
                memory_bytes,
            });
        }
        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                queue.push_back(kid);
            }
        }
    }
    result
}

#[cfg(not(target_os = "windows"))]
pub fn query_process_tree_details(_root_pid: u32) -> Vec<ChildProcessInfo> {
    Vec::new()
}

/// Returns total Working Set memory (bytes) of `root_pid` and all its descendant processes.
/// Uses native Windows Toolhelp32 + PSAPI (`<1 ms`, no subprocess).
pub fn query_process_tree_memory_bytes(root_pid: u32) -> Option<u64> {
    let details = query_process_tree_details(root_pid);
    if details.is_empty() {
        return None;
    }
    Some(details.iter().map(|d| d.memory_bytes).sum())
}

/// Checks whether an OS process with `pid` is still alive.
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Ok(out) = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let needle = format!("\"{pid}\"");
        text.contains(&needle)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
        false
    }
}

/// Saves currently running processes with PIDs so they survive app restarts.
pub fn save_running_procs(app_data_dir: &Path, runs: &[ProcessRunRecord]) {
    let alive: Vec<&ProcessRunRecord> = runs
        .iter()
        .filter(|r| matches!(r.status, ProcessRunStatus::Running) && r.pid.is_some())
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&alive) {
        let _ = std::fs::create_dir_all(app_data_dir);
        let _ = std::fs::write(running_procs_path(app_data_dir), json);
    }
}

/// Loads saved running processes and keeps only those whose OS PID is still alive.
pub fn load_alive_procs(app_data_dir: Option<&Path>) -> Vec<ProcessRunRecord> {
    let Some(dir) = app_data_dir else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(running_procs_path(dir)) else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Vec<ProcessRunRecord>>(&raw) else {
        return Vec::new();
    };
    parsed
        .into_iter()
        .filter(|r| r.pid.is_some_and(is_pid_alive))
        .collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessSummary {
    pub running: usize,
    pub success: usize,
    pub failed: usize,
}

pub fn summarize_runs(runs: &[ProcessRunRecord]) -> ProcessSummary {
    let mut s = ProcessSummary::default();
    for r in runs {
        match r.status {
            ProcessRunStatus::Running => s.running += 1,
            ProcessRunStatus::Success => s.success += 1,
            ProcessRunStatus::Error(_) => s.failed += 1,
        }
    }
    s
}

pub fn app_log_path(app_data_dir: Option<&Path>, app_name: &str, kind: ProcessRunKind) -> PathBuf {
    let base = app_data_dir
        .map(|d| d.join("logs"))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&base);
    let safe_name: String = app_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let kind_slug = match kind {
        ProcessRunKind::Dev => "dev",
        ProcessRunKind::BuildDeploy => "build",
        ProcessRunKind::Prod => "prod",
    };
    base.join(format!("app-{safe_name}-{kind_slug}.log"))
}

/// Runs `command` completely hidden (`CREATE_NO_WINDOW`) writing stdout+stderr to `log_path`.
pub fn run_hidden_to_log(workdir: &Path, command: &str, log_path: &Path) -> Result<i32, String> {
    if command.trim().is_empty() {
        return Err("Command is empty.".into());
    }
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::File::create(log_path)
        .map_err(|e| format!("Failed to create log '{}': {e}", log_path.display()))?;
    let file_err = file
        .try_clone()
        .map_err(|e| format!("Failed to clone log handle: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new("cmd")
            .args(["/C", command])
            .current_dir(workdir)
            .stdout(file)
            .stderr(file_err)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to run command: {e}"))?;
        Ok(status.code().unwrap_or(-1))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (workdir, file, file_err);
        Ok(0)
    }
}

/// Opens a visible PowerShell window tailing `log_path` live for inspection in UTF-8.
pub fn open_log_in_window(log_path: &Path, title: &str) {
    #[cfg(target_os = "windows")]
    {
        let escaped = log_path.display().to_string().replace('\'', "''");
        let ps_cmd = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; chcp 65001 > $null; if (Test-Path '{escaped}') {{ Get-Content -Path '{escaped}' -Encoding UTF8 -Tail 150 -Wait }} else {{ Write-Host 'No log file yet: {escaped}' }}"
        );
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", title, "powershell", "-NoExit", "-Command", &ps_cmd])
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (log_path, title);
    }
}

/// Runs `command` hidden and writes stdout+stderr to `log_path`, then deploys on success.
pub fn build_and_deploy_prod_logged(
    source_root: &Path,
    prod_dir: &Path,
    build_command: &str,
    log_path: &Path,
) -> Result<String, String> {
    let code = run_hidden_to_log(source_root, build_command, log_path)?;
    if code != 0 {
        return Err(format!("Build exited with code {code}. Open log to inspect."));
    }
    copy_build_to_deploy_dir(source_root, prod_dir)
}

/// Opens a visible terminal window running `command` inside `workdir`.
pub fn launch_command_in_terminal(workdir: &Path, title: &str, command: &str) {
    if command.trim().is_empty() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", title, "cmd", "/K", command])
            .current_dir(workdir)
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (workdir, title, command);
    }
}

/// Copies recognized production output (`target/release/*.exe` or `dist/`) into `deploy_dir`
/// so dev builds never overwrite the deployed production copy.
pub fn copy_build_to_deploy_dir(source_root: &Path, deploy_dir: &Path) -> Result<String, String> {
    if deploy_dir.as_os_str().is_empty() {
        return Err("Deploy directory is empty.".into());
    }
    std::fs::create_dir_all(deploy_dir)
        .map_err(|e| format!("Failed to create deploy dir '{}': {e}", deploy_dir.display()))?;

    let mut copied = 0usize;
    let release_dir = source_root.join("target").join("release");
    if release_dir.is_dir() {
        for entry in std::fs::read_dir(&release_dir)
            .map_err(|e| format!("Failed to read target/release: {e}"))?
            .flatten()
        {
            let p = entry.path();
            if p.is_file() && p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
                let dest = deploy_dir.join(entry.file_name());
                std::fs::copy(&p, &dest)
                    .map_err(|e| format!("Failed to copy '{}': {e}", p.display()))?;
                copied += 1;
            }
        }
    }
    if copied == 0 {
        for (rel, label) in [(".output", ".output/"), ("dist", "dist/"), (".next", ".next/")] {
            let candidate = source_root.join(rel);
            if candidate.is_dir() {
                let target = if rel == "dist" {
                    deploy_dir.to_path_buf()
                } else {
                    deploy_dir.join(rel)
                };
                copy_dir_recursive(&candidate, &target)?;
                return Ok(format!("Copied {label} -> {}", target.display()));
            }
        }
    }
    if copied == 0 {
        return Err("No target/release/*.exe, .output/, dist/, or .next/ artifact found to copy.".into());
    }
    Ok(format!("Copied {copied} executable(s) -> {}", deploy_dir.display()))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("mkdir '{}': {e}", dst.display()))?;
    for entry in std::fs::read_dir(src)
        .map_err(|e| format!("readdir '{}': {e}", src.display()))?
        .flatten()
    {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_recursive(&p, &target)?;
        } else if p.is_file() {
            std::fs::copy(&p, &target)
                .map_err(|e| format!("copy '{}': {e}", p.display()))?;
        }
    }
    Ok(())
}

/// Runs `tm_core::discovery::discover` against a user-selected directory (read-only).
pub fn discover_folder(path: &Path) -> Result<DiscoveryReport, String> {
    discover(path).map_err(|e| e.to_string())
}

pub fn default_native_settings() -> Result<GlobalSettings, String> {
    let platform = NativePlatform;
    default_settings(&platform).map_err(|e| e.to_string())
}

pub fn save_native_settings(settings: &GlobalSettings) -> Result<PathBuf, String> {
    let platform = NativePlatform;
    let path = platform
        .config_dir()
        .map_err(|e| e.to_string())?
        .join("settings.json");
    save_settings(&path, settings).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn port_conflict_label(conflict: PortConflict) -> &'static str {
    match conflict {
        PortConflict::NextFree => "NextFree",
        PortConflict::AskOverride => "AskOverride",
    }
}

pub fn toggle_port_conflict(conflict: PortConflict) -> PortConflict {
    match conflict {
        PortConflict::NextFree => PortConflict::AskOverride,
        PortConflict::AskOverride => PortConflict::NextFree,
    }
}

pub fn format_stack_suggestion(s: &StackSuggestion) -> String {
    let pm = s
        .package_manager
        .map(|p| format!(" · {p:?}"))
        .unwrap_or_default();
    format!("{:?}{pm}", s.kind)
}

/// Runs `tm_core::doctor::run_doctor` against the real native platform and settings file.
pub fn run_native_doctor() -> DoctorReport {
    let platform = NativePlatform;
    let set_path = platform
        .config_dir()
        .map(|p| p.join("settings.json"))
        .unwrap_or_else(|_| PathBuf::from("settings.json"));
    run_doctor(&platform, &set_path)
}

pub fn doctor_status_label(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Ok => "OK",
        CheckStatus::Warn => "WARN",
        CheckStatus::Fail => "FAIL",
    }
}

pub const COMMON_DEV_PORTS: [u16; 4] = [3000, 5173, 5432, 8080];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortProbe {
    pub port: u16,
    pub in_use: bool,
}

/// Non-invasive loopback probe to check whether a local TCP port is currently listening.
pub fn probe_local_port(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok()
}

pub fn probe_common_ports() -> Vec<PortProbe> {
    COMMON_DEV_PORTS
        .iter()
        .map(|&port| PortProbe {
            port,
            in_use: probe_local_port(port),
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct AppManagerSnapshot {
    pub registry_file: Option<PathBuf>,
    pub settings_file: Option<PathBuf>,
    pub apps: Vec<AppRecord>,
    pub ports: Vec<PortProbe>,
    pub doctor: Option<DoctorReport>,
    pub settings: Option<GlobalSettings>,
    pub schema_version: u32,
    pub error: Option<String>,
}

impl AppManagerSnapshot {
    pub fn active_port_count(&self) -> usize {
        self.ports.iter().filter(|p| p.in_use).count()
    }
}

impl Default for AppManagerSnapshot {
    fn default() -> Self {
        Self {
            registry_file: None,
            settings_file: None,
            apps: Vec::new(),
            ports: Vec::new(),
            doctor: None,
            settings: None,
            schema_version: tm_domain::APP_REGISTRY_SCHEMA_VERSION,
            error: None,
        }
    }
}

impl AppManagerSnapshot {
    /// Reads the real `tm-app-manager` registry and settings from the OS data/config dirs.
    /// Never fabricates demo entries and never overwrites a damaged registry file.
    pub fn load_native() -> Self {
        let platform = NativePlatform;
        let reg_path = registry_path(&platform).ok();
        let set_path = platform.config_dir().ok().map(|p| p.join("settings.json"));

        let mut errors: Vec<String> = Vec::new();
        let registry: AppRegistry = match &reg_path {
            Some(path) => match load_registry(path) {
                Ok(reg) => reg,
                Err(err) => {
                    errors.push(format!("registry: {err}"));
                    AppRegistry::default()
                }
            },
            None => {
                errors.push("Unable to resolve platform data directory".to_string());
                AppRegistry::default()
            }
        };

        let settings: Option<GlobalSettings> = match &set_path {
            Some(path) if path.exists() => match load_settings(path) {
                Ok(settings) => Some(settings),
                Err(err) => {
                    errors.push(format!("settings: {err}"));
                    None
                }
            },
            _ => None,
        };

        Self {
            registry_file: reg_path,
            settings_file: set_path,
            apps: registry.apps,
            ports: probe_common_ports(),
            doctor: None,
            settings,
            schema_version: registry.schema_version,
            error: (!errors.is_empty()).then(|| errors.join(" | ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_is_empty_and_clean() {
        let snap = AppManagerSnapshot::default();
        assert!(snap.apps.is_empty());
        assert!(snap.ports.is_empty());
        assert!(snap.error.is_none());
        assert_eq!(snap.schema_version, tm_domain::APP_REGISTRY_SCHEMA_VERSION);
    }

    #[test]
    fn probe_local_port_detects_bound_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local addr").port();
        assert!(probe_local_port(port));
        drop(listener);
        assert!(!probe_local_port(port));
    }

    #[test]
    fn doctor_status_labels_match_variants() {
        assert_eq!(doctor_status_label(CheckStatus::Ok), "OK");
        assert_eq!(doctor_status_label(CheckStatus::Warn), "WARN");
        assert_eq!(doctor_status_label(CheckStatus::Fail), "FAIL");
    }

    #[test]
    fn port_conflict_toggle_and_labels() {
        assert_eq!(port_conflict_label(PortConflict::NextFree), "NextFree");
        assert_eq!(
            port_conflict_label(toggle_port_conflict(PortConflict::NextFree)),
            "AskOverride"
        );
        assert_eq!(
            toggle_port_conflict(PortConflict::AskOverride),
            PortConflict::NextFree
        );
    }

    #[test]
    fn discover_folder_reports_stacks_on_valid_dir() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname=\"demo\"\n")
            .expect("write Cargo.toml");
        let report = discover_folder(dir.path()).expect("discover");
        assert!(!report.stacks.is_empty());
    }

    #[test]
    fn workspace_config_roundtrips_and_effective_prod_dir_prefers_override() {
        let dir = tempfile::tempdir().expect("tempdir");
        let ws = AppManagerWorkspaceConfig {
            workspace_root: r"D:\Applications".into(),
            default_prod_root: r"D:\ProdApps".into(),
            hide_cmd: true,
            prod_port_offset: 100,
        };
        assert_eq!(effective_prod_port(Some(3000), ws.prod_port_offset), Some(3100));
        assert_eq!(effective_prod_port(None, ws.prod_port_offset), None);
        ws.save(dir.path()).expect("save ws");
        assert_eq!(AppManagerWorkspaceConfig::load(Some(dir.path())), ws);

        let default_cfg = AppDeployConfig::default();
        assert_eq!(
            effective_prod_dir(&ws, &default_cfg, "my-app"),
            Some(PathBuf::from("D:/ProdApps/my-app"))
        );
        let override_cfg = AppDeployConfig {
            prod_dir: r"E:\CustomProd".into(),
            ..Default::default()
        };
        assert_eq!(
            effective_prod_dir(&ws, &override_cfg, "my-app"),
            Some(PathBuf::from("E:/CustomProd"))
        );
    }

    #[test]
    fn find_prod_executable_and_is_prod_ready_detect_exe() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(!is_prod_ready(dir.path()));
        let exe = dir.path().join("demo-app.exe");
        std::fs::write(&exe, b"MZ").expect("write stub exe");
        assert!(is_prod_ready(dir.path()));
        assert_eq!(find_prod_executable(dir.path()), Some(exe));
    }

    #[test]
    fn parse_port_from_script_handles_common_formats() {
        assert_eq!(parse_port_from_script("nuxt dev --port 3005"), Some(3005));
        assert_eq!(parse_port_from_script("vite --port=5179"), Some(5179));
        assert_eq!(parse_port_from_script("next dev -p 3020"), Some(3020));
        assert_eq!(parse_port_from_script("PORT=4100 node server.js"), Some(4100));
        assert_eq!(parse_port_from_script("nuxt dev"), None);
    }

    #[test]
    fn format_port_env_prefix_sets_port_and_nitro_port() {
        assert_eq!(format_port_env_prefix(None), "");
        assert_eq!(
            format_port_env_prefix(Some(3100)),
            "set PORT=3100 && set NITRO_PORT=3100 && "
        );
    }

    #[test]
    fn auto_assign_ports_reads_dev_local_and_resolves_collisions() {
        let d1 = tempfile::tempdir().unwrap();
        let d2 = tempfile::tempdir().unwrap();
        std::fs::write(
            d1.path().join("package.json"),
            r#"{"scripts":{"dev:local":"nuxt dev --port 3010"}}"#,
        )
        .unwrap();
        std::fs::write(
            d2.path().join("package.json"),
            r#"{"scripts":{"dev:local":"nuxt dev --port 3010"}}"#,
        )
        .unwrap();
        let projects = vec![
            WorkspaceProject {
                name: "a".into(),
                path: d1.path().to_path_buf(),
                stacks: Vec::new(),
                dev_command: "npm run dev".into(),
                build_command: "npm run build".into(),
            },
            WorkspaceProject {
                name: "b".into(),
                path: d2.path().to_path_buf(),
                stacks: Vec::new(),
                dev_command: "npm run dev".into(),
                build_command: "npm run build".into(),
            },
        ];
        let mut configs = BTreeMap::new();
        let changed = auto_assign_ports(&projects, &mut configs, 100);
        assert_eq!(changed, 2);
        let p1 = configs[&d1.path().display().to_string()].dev_port.unwrap();
        let p2 = configs[&d2.path().display().to_string()].dev_port.unwrap();
        assert_eq!(p1, 3010);
        assert_ne!(p1, p2);
        assert_eq!(
            configs[&d1.path().display().to_string()].dev_command,
            "npm run dev:local"
        );
    }

    #[test]
    fn auto_assign_ports_reserves_dev_local_before_generic_apps() {
        let d_generic = tempfile::tempdir().unwrap();
        let d_cms = tempfile::tempdir().unwrap();
        std::fs::write(d_generic.path().join("package.json"), r#"{"scripts":{"dev":"node index.js"}}"#).unwrap();
        std::fs::write(
            d_cms.path().join("package.json"),
            r#"{"scripts":{"dev:local":"nuxt dev --port 3000"}}"#,
        )
        .unwrap();
        let projects = vec![
            WorkspaceProject {
                name: "aaa-generic".into(),
                path: d_generic.path().to_path_buf(),
                stacks: Vec::new(),
                dev_command: "npm run dev".into(),
                build_command: "npm run build".into(),
            },
            WorkspaceProject {
                name: "nuxt4-cms".into(),
                path: d_cms.path().to_path_buf(),
                stacks: Vec::new(),
                dev_command: "npm run dev".into(),
                build_command: "npm run build".into(),
            },
        ];
        let mut configs = BTreeMap::new();
        auto_assign_ports(&projects, &mut configs, 100);
        // nuxt4-cms MUST keep its explicit dev:local port 3000!
        assert_eq!(configs[&d_cms.path().display().to_string()].dev_port, Some(3000));
        assert_ne!(configs[&d_generic.path().display().to_string()].dev_port, Some(3000));
    }

    #[test]
    fn summarize_runs_counts_running_success_and_error() {
        let mk = |id: u64, status: ProcessRunStatus| ProcessRunRecord {
            id,
            app_name: "a".into(),
            app_key: "k".into(),
            kind: ProcessRunKind::BuildDeploy,
            status,
            log_path: PathBuf::from("a.log"),
            started_at: "t".into(),
            finished_at: None,
            exit_code: None,
            pid: None,
        };
        let runs = vec![
            mk(1, ProcessRunStatus::Running),
            mk(2, ProcessRunStatus::Success),
            mk(3, ProcessRunStatus::Success),
            mk(4, ProcessRunStatus::Error("exit 1".into())),
        ];
        assert_eq!(
            summarize_runs(&runs),
            ProcessSummary {
                running: 1,
                success: 2,
                failed: 1,
            }
        );
    }
}
