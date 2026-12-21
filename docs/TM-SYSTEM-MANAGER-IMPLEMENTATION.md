# TM System Manager
## Product Architecture & AI Implementation Specification

> **Document type:** Product direction + technical implementation specification  
> **Target:** Windows desktop first  
> **Language:** Rust  
> **Native UI framework:** GPUI  
> **Design system:** Linear Flat Glassmorphism & Bento UI — Square / Flat Metro, Borderless  
> **Status:** Architecture baseline for implementation  
> **Project principle:** Unify the desktop experience and shared infrastructure without collapsing independent module responsibilities.

---

# 1. Product vision

## 1.1. Overview

**TM System Manager** is a unified native Windows desktop application for managing the user's development environment, application lifecycle, data services, Windows maintenance utilities, and legitimate Windows/Office license information.

It consolidates the capabilities of:

1. `tm-data-manager`
2. `tm-app-manager`
3. `tm-win-care`

The unified product also introduces a dedicated **License Center** for viewing activation and license information and guiding users through legitimate troubleshooting.

The product should feel like one coherent desktop control center. Users should not need to launch several separate utilities for related operational tasks.

## 1.2. Core product principles

- One desktop application, one navigation model, one settings experience.
- Native Rust UI using GPUI; no WebView-based frontend.
- Modular architecture: each domain remains independently testable and maintainable.
- Shared infrastructure is implemented once and reused.
- UI must not own business logic or long-running operations.
- Core operations should continue when the UI is closed where the operation and application lifecycle permit it.
- Destructive or privileged operations require clear confirmation and appropriate authorization.
- Prefer safe, reversible operations and explicit previews.
- No hidden system changes, silent license circumvention, or unauthorized activation bypass.
- Keep the initial implementation practical: compile modules into the desktop application rather than introducing a complex dynamic plugin runtime prematurely.

## 1.3. Product naming

Recommended product name:

**TM System Manager**

Suggested executable and repository naming:

- Product display name: `TM System Manager`
- Repository: `tm-system-manager`
- Desktop package: `tm-system-manager`
- Main executable: `tm-system-manager.exe`
- Optional CLI executable: `tm-system-manager-cli.exe`

The product name is intentionally broad enough to support future system and application-management modules.

---

# 2. Scope and module map

## 2.1. Main modules

| Module | Origin | Responsibility |
|---|---|---|
| Overview | New shell | Unified system and workload overview |
| Data Manager | `tm-data-manager` | Database connections, exploration, backup, restore, migration and data tools |
| App Manager | `tm-app-manager` | Projects, environments, builds, staging, releases, deployment, processes and updates |
| Windows Care | `tm-win-care` | Windows diagnostics, maintenance, monitoring and safe utilities |
| License Center | New / existing capability | Windows and Office license/activation information and legitimate troubleshooting |
| File Manager | Shared capability | App-managed files, downloads, artifacts and file operations |
| Downloads & Updates | Shared capability | Download queue, update checks, package verification and installation workflows |
| Task Center | Shared capability | Long-running jobs, progress, logs, cancellation and history |
| Settings | Shared shell | Global settings and module-specific settings |

## 2.2. Module independence

The application is unified at the shell and integration layers, not by merging every domain into one large crate.

Each module must:

- Own its domain models and use cases.
- Expose a small, explicit module interface to the application shell.
- Avoid direct dependencies on other feature modules wherever possible.
- Use shared infrastructure through stable interfaces.
- Be testable without launching the full desktop UI.
- Keep module-specific configuration namespaced.
- Support enable/disable visibility through application configuration where appropriate.
- Avoid requiring unrelated modules to be initialized for its basic operation.

The shell is responsible for module registration, navigation, global status, permissions, and shared services.

## 2.3. Recommended module boundaries

### Data Manager

Responsibilities:

- Database connection profiles.
- Connection testing.
- Database and schema/collection exploration.
- Table and collection browsing.
- Query workspace appropriate to each supported database.
- Data import and export.
- Backup and restore.
- Schema inspection.
- Migration planning and execution.
- Connection health and operation history.
- Credential references through the shared secure-storage interface.

Potential database providers should be implemented behind provider adapters. Initial providers must be selected based on the existing `tm-data-manager` implementation and actual project needs. Do not claim a provider is supported until its adapter and tests exist.

### App Manager

Responsibilities:

- Project registry.
- Configurable project roots.
- Environment management: DEV, STAGING and PROD.
- Build profiles and build execution.
- Runtime and process management.
- Port inspection and conflict detection.
- Start, stop, restart and health checks.
- Release management.
- Download and update management.
- GitHub Releases integration and configurable alternative update sources.
- Version history and rollback where a safe rollback strategy exists.
- Logs and diagnostics.
- Artifact and staging directory management.

Preserve the established staging requirement:

- Default staging location should be inside the application/project directory unless the user changes it.
- The staging path must be configurable per project.
- DEV, STAGING and PROD must not overwrite one another.
- Build output destinations must be explicit and validated.
- A production build must never silently overwrite development source files or an active production installation.
- Before a build, show the resolved source, output and target environment.
- Use safe replacement strategies, such as versioned release directories and an explicit switch/activation step, where practical.
- Retain the ability to run DEV and PROD side by side when ports and runtime requirements permit it.

### Windows Care

Responsibilities:

- System information.
- Hardware and resource monitoring.
- CPU, memory, disk and network overview.
- Startup application inspection and management.
- Installed application inventory.
- Windows service inspection and permitted management.
- Disk and storage diagnostics.
- Temporary-file cleanup with preview.
- Network diagnostics.
- Windows Update status and troubleshooting guidance.
- System integrity and repair workflows using supported Windows mechanisms.
- Restore-point guidance or creation where available and authorized.
- Maintenance history.

Safety requirements:

- Clearly distinguish read-only diagnostics from operations that modify the system.
- Show what will change before cleanup, repair, service changes or startup changes.
- Require confirmation for destructive or privileged operations.
- Do not disable security controls, antivirus, firewall, updates or essential services as a generic “optimization” shortcut.
- Do not delete user data or application data without explicit selection and confirmation.
- Record operation results and errors.
- Use a privileged helper only for operations that genuinely require elevation.

### License Center

Responsibilities:

- Display Windows edition and activation status using supported system interfaces.
- Display installed Office product/version information where available.
- Display activation/license status where supported by legitimate system interfaces.
- Show license-related diagnostic information and error codes.
- Provide official troubleshooting guidance.
- Help the user identify the correct installed Office product and version.

Restrictions:

- Do not implement unauthorized activation, license bypass, KMS abuse, credential theft, or tampering with licensing services.
- Do not expose product keys or secrets in logs.
- Mask sensitive license information by default.
- Do not claim that an activation state is valid unless it is confirmed by an appropriate system source.

### Shared File Manager

Responsibilities:

- Manage files created or downloaded by TM System Manager.
- Show download and build artifact locations.
- Provide safe open-folder and copy-path actions.
- Support configurable storage roots.
- Track file metadata and ownership where necessary.
- Avoid treating arbitrary user files as application-owned cleanup targets.

### Downloads & Updates

Responsibilities:

- Shared download queue.
- Download progress, pause/resume where supported, retry and cancellation.
- Source and destination display.
- Integrity verification using trusted checksums/signatures when available.
- Release metadata parsing.
- Update check policies: manual, on launch, and scheduled where appropriate.
- User approval before installation or restart when needed.
- Update history and failure recovery.
- GitHub Releases as an initial source, with a provider interface for other sources.

Update security requirements:

- Never execute an unverified downloaded file automatically.
- Validate source, version, architecture and package format.
- Verify signatures or checksums when published by the source.
- Keep current installation recoverable during update.
- Do not silently downgrade or replace a newer version.
- Separate “check for update”, “download”, “verify” and “install” stages.

### Task Center

Responsibilities:

- Unified task list for builds, backups, restores, downloads, migrations, scans and maintenance.
- Progress and phase information.
- Start time, duration, status and originating module.
- Logs and structured events.
- Cancellation when the underlying operation supports safe cancellation.
- Retry only when the operation is safe to retry.
- Task history and filtering.
- Clear distinction between queued, running, succeeded, failed, cancelled and needs-attention states.

---

# 3. Application architecture

## 3.1. Architecture overview

Use a layered modular architecture:

```text
┌──────────────────────────────────────────────────────────────┐
│                    TM System Manager                          │
│                  GPUI Native Desktop Shell                    │
│                                                              │
│  Navigation · Windows · Views · Commands · Theme · Shortcuts  │
└──────────────────────────────┬───────────────────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────┐
│                    Application Layer                          │
│                                                              │
│  Module Registry · App State · Use Cases · Permissions        │
│  Task Coordination · Notifications · Cross-module workflows  │
└──────────────┬───────────────┬────────────────┬───────────────┘
               │               │                │
       ┌───────▼──────┐ ┌──────▼──────┐ ┌───────▼────────┐
       │ Data Manager│ │ App Manager │ │ Windows Care   │
       │ Domain/Core │ │ Domain/Core │ │ Domain/Core    │
       └───────┬──────┘ └──────┬──────┘ └───────┬────────┘
               │               │                │
               └───────────────┼────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────┐
│                    Shared Infrastructure                      │
│                                                              │
│ Config · Storage · Security · Event Bus · Task Engine         │
│ Logging · Monitoring · Network · Downloads · Updates          │
│ Filesystem · Process · Platform Abstraction                   │
└──────────────────────────────┬───────────────────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────┐
│                  Operating System / Providers                 │
│                                                              │
│ Windows APIs · Database Drivers · GitHub Releases · Filesystem│
│ Processes · Network · Installed Software · Office/Windows    │
└──────────────────────────────────────────────────────────────┘
```

## 3.2. Dependency rules

1. `tm-core` must not depend on GPUI.
2. Domain crates must not depend on GPUI or desktop view code.
3. Feature modules must not import private implementation details from other feature modules.
4. Shared services must expose interfaces and typed errors.
5. UI invokes application commands/use cases; it must not directly execute shell commands or database operations.
6. Long-running work must run outside the UI event handler.
7. UI state and operation state must be separated.
8. Platform-specific code must be isolated behind platform abstractions.
9. Windows-only functionality must be gated with target-specific compilation where needed.
10. Avoid circular dependencies between crates.

## 3.3. GPUI requirements

Use **GPUI** as the only desktop UI framework.

- Native Rust-rendered interface.
- No HTML/CSS frontend.
- No WebView.
- No React or TypeScript UI.
- No Electron or Tauri shell.
- Use GPUI entities, views, actions, focus handling and event subscriptions according to the selected GPUI version.
- Keep GPUI-specific code in the UI/application shell layer.
- Pin the GPUI version consistently across the workspace.
- The existing GPUI template is the source of truth for project bootstrap, window setup, titlebar, build configuration and supported APIs. Do not recreate or replace those foundations unnecessarily.

The previously selected GPUI template baseline used GPUI 0.3.0 and associated platform dependencies. Before implementation, inspect the actual template's `Cargo.toml`, lockfile and example code, then preserve its exact compatible versions. Do not upgrade GPUI or related crates without a documented reason and a successful build.

## 3.4. Background operations

Long-running work must not block GPUI rendering or input.

Examples:

- Database backup/restore.
- Database migrations.
- Project builds.
- Downloads and update checks.
- Process health checks.
- System scans.
- Cleanup and repair operations.

Use asynchronous execution and a task coordinator. Each task should report typed progress events to the Task Center.

The UI may close while a task continues only when the operation is hosted by a still-running application/background process. Do not promise persistence after the entire application process exits unless a separate worker/service has actually been implemented.

## 3.5. Privileged operations

Do not run the entire desktop application as Administrator by default.

Use a separate, narrowly scoped privileged helper for operations requiring elevation:

- Explicit request from the main application.
- Clear user consent through Windows elevation.
- Strict command/request allowlist.
- Validate every input.
- No arbitrary command execution interface.
- Structured request and response protocol.
- Audit log without secrets.
- Helper version compatibility check.
- Fail closed when the helper is missing or incompatible.

Read-only functions should run without elevation whenever possible.

---

# 4. Rust workspace and repository structure

The user already has Rust application templates, including a GPUI template. **Use that template as the starting point.** The structure below is a target organization, not permission to discard or duplicate useful template files.

```text
tm-system-manager/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml              # only if already required by template
├── README.md
├── LICENSE
│
├── apps/
│   ├── desktop/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── main.rs
│   │       ├── app.rs
│   │       ├── shell/
│   │       ├── navigation/
│   │       ├── windows/
│   │       ├── commands/
│   │       └── state/
│   │
│   └── cli/                         # optional; implement only if useful
│       ├── Cargo.toml
│       └── src/
│
├── crates/
│   ├── tm-core/
│   ├── tm-domain/
│   ├── tm-config/
│   ├── tm-runtime/
│   ├── tm-event-bus/
│   ├── tm-task-engine/
│   ├── tm-storage/
│   ├── tm-security/
│   ├── tm-platform/
│   ├── tm-filesystem/
│   ├── tm-process/
│   ├── tm-network/
│   ├── tm-monitor/
│   ├── tm-logs/
│   ├── tm-download/
│   ├── tm-update/
│   ├── tm-ui-kit/
│   └── tm-ipc/                      # if helper IPC is needed
│
├── modules/
│   ├── data-manager/
│   │   ├── Cargo.toml
│   │   └── src/
│   ├── app-manager/
│   │   ├── Cargo.toml
│   │   └── src/
│   ├── windows-care/
│   │   ├── Cargo.toml
│   │   └── src/
│   └── license-center/
│       ├── Cargo.toml
│       └── src/
│
├── helpers/
│   └── windows-privileged/
│       ├── Cargo.toml
│       └── src/
│
├── assets/
│   ├── icons/
│   ├── fonts/
│   └── illustrations/
│
├── config/
│   ├── defaults/
│   └── schemas/
│
├── docs/
│   ├── architecture/
│   ├── modules/
│   ├── design-system/
│   ├── security/
│   ├── operations/
│   └── migration/
│
└── tests/
    ├── integration/
    └── fixtures/
```

## 4.1. Crate responsibilities

| Crate | Responsibility |
|---|---|
| `tm-core` | Common result/error types, identifiers and shared primitives |
| `tm-domain` | Shared domain abstractions only; do not turn this into a dumping ground |
| `tm-config` | Typed configuration, defaults, migration and validation |
| `tm-runtime` | Application lifecycle and runtime coordination |
| `tm-event-bus` | Typed internal event distribution |
| `tm-task-engine` | Task lifecycle, progress, cancellation and history integration |
| `tm-storage` | Application metadata and local persistence |
| `tm-security` | Secret references, redaction and secure-storage adapters |
| `tm-platform` | OS abstraction and platform capability detection |
| `tm-filesystem` | Safe filesystem operations and path validation |
| `tm-process` | Process lifecycle and process inspection |
| `tm-network` | HTTP/network abstractions and connectivity checks |
| `tm-monitor` | Resource and health monitoring |
| `tm-logs` | Structured logs, filtering and export |
| `tm-download` | Download queue and transfer logic |
| `tm-update` | Release metadata, update policy and safe update orchestration |
| `tm-ui-kit` | GPUI design tokens and reusable UI components; no business logic |
| `tm-ipc` | Typed IPC protocol for privileged helper if required |

Feature module crates own their use cases and domain-specific provider adapters.

## 4.2. Do not over-fragment prematurely

The target structure is modular, but implementation should follow the existing template and actual feature boundaries.

- Do not create empty crates solely to match this tree.
- Do not split a small cohesive module into many crates without a dependency or testing benefit.
- Do not copy a complete implementation into a new crate and leave the original active.
- Keep one authoritative implementation for each capability.
- Record crate-boundary changes in architecture decision records.

---

# 5. UI and design system

## 5.1. Design direction

The visual direction is:

**Linear Flat Glassmorphism & Bento UI + Square / Flat Metro + Borderless.**

Interpretation:

- Linear-inspired hierarchy and restrained visual language.
- Bento-style information grouping and dashboard composition.
- Subtle glass-like layering through restrained background contrast and translucency where supported.
- Flat Metro geometry: square corners and clear rectangular surfaces.
- No rounded corners.
- No decorative borders.
- No excessive shadows or gradients.
- Information density should be high but readable.
- Avoid visual clutter and unnecessary ornament.

This is not a rounded-card dashboard. Do not use rounded containers as a default design pattern.

## 5.2. Strict geometry rules

| Element | Rule |
|---|---|
| Cards / Bento cells | Square corners; radius 0 |
| Buttons | Square corners; radius 0 |
| Inputs | Square corners; radius 0 |
| Menus | Square corners; radius 0 |
| Dialogs / modals | Square corners; radius 0 |
| Side panels | Square corners; radius 0 |
| Tooltips | Square corners; radius 0 |
| Borders | No decorative outlines |
| Dividers | Use spacing or subtle background shifts; avoid visible border lines |
| Shadows | Minimal; use only when needed for layer separation |

If the GPUI template has default rounded components, override them in the shared UI kit rather than patching each view independently.

## 5.3. Glassmorphism interpretation

Use restrained layered surfaces:

- Main application background.
- Sidebar surface with a slight tonal difference.
- Main content surface.
- Elevated overlay surface for menus and dialogs.
- Optional low-opacity translucent surfaces only where the platform and GPUI rendering support them reliably.

Do not rely on blur or transparency for essential text contrast. The interface must remain readable in both themes and on different displays.

## 5.4. Color and theme tokens

Implement centralized semantic design tokens. Avoid hard-coded colors in feature views.

Suggested semantic tokens:

```text
background
background-subtle
surface
surface-muted
surface-elevated
surface-hover
surface-active

text-primary
text-secondary
text-muted
text-inverted

accent
accent-hover
success
warning
danger
info

selection
focus
overlay
```

Provide separate Light and Dark token sets.

Requirements:

- Theme selection: System / Light / Dark.
- Theme preference persists across restarts.
- All modules use the same semantic tokens.
- Status colors must be consistent across cards, tables, logs and task indicators.
- Do not use color as the only way to convey status; include text and/or icons.

## 5.5. Typography and spacing

- Use a restrained modern sans-serif font stack supported by the template and target platform.
- Establish consistent type scale for page title, section title, body, metadata and code/log content.
- Use a spacing scale shared by all modules.
- Prefer compact controls appropriate for a desktop power-user application.
- Keep dense tables readable with consistent row heights and alignment.
- Avoid oversized marketing-style headings inside operational screens.

## 5.6. Main application layout

Recommended shell:

```text
┌─────────────────────────────────────────────────────────────────┐
│ Custom Titlebar                                  Window Controls │
├────────────────┬────────────────────────────────────────────────┤
│                │ Topbar: Breadcrumb / Search / Quick Actions     │
│ Sidebar        ├────────────────────────────────────────────────┤
│                │                                                │
│ Overview       │ Main Content                                   │
│ Data Manager   │                                                │
│ App Manager    │ Bento Dashboard / Tables / Forms / Workspaces   │
│ Windows Care   │                                                │
│ License Center │                                                │
│ Downloads      │                                                │
│ Task Center    │                                                │
│                │                                                │
│ Settings       ├────────────────────────────────────────────────┤
│                │ Statusbar: Background Tasks / System Status     │
└────────────────┴────────────────────────────────────────────────┘
```

Preserve the GPUI template's custom titlebar and native window behavior. Do not add a release CMD window in normal production launches.

### Sidebar

- Fixed or collapsible width.
- Square active indicator or flat background selection.
- Module icons and labels.
- Optional module status indicator.
- Clear separation between primary modules and utility navigation.
- No rounded navigation pills.

### Topbar

- Breadcrumbs or current module title.
- Global search entry point.
- Contextual actions.
- Notification/task indicator.
- Theme and application menu where appropriate.

### Main content

- Responsive to window size.
- Use Bento grids for overview and high-level module landing pages.
- Use tables and split panes for data-heavy workflows.
- Avoid forcing every screen into cards.
- Preserve useful keyboard navigation and focus behavior.

### Statusbar

- Background task count and status.
- Connection or runtime status where relevant.
- Update availability.
- No noisy continuous animation.

## 5.7. Reusable GPUI components

Implement shared components in `tm-ui-kit` using the GPUI APIs supported by the pinned template version.

Expected component families:

- Application shell.
- Sidebar navigation item.
- Topbar and breadcrumb.
- Statusbar.
- Bento cell / flat panel.
- Metric tile.
- Data table and table toolbar.
- Search input.
- Text input and select.
- Checkbox and toggle.
- Tabs.
- Context menu.
- Dropdown menu.
- Command palette.
- Modal / dialog.
- Slideover / side panel.
- Toast / notification.
- Progress indicator.
- Task row.
- Empty state.
- Loading state.
- Error state.
- Confirmation view.
- Code/log viewer.
- File and folder picker integration.

Component requirements:

- Square geometry by default.
- Borderless appearance by default.
- Semantic theme tokens.
- Keyboard focus and accessibility considerations.
- Consistent loading, disabled, hover and selected states.
- No module-specific business logic.

## 5.8. Interaction patterns

Use:

- Modal for focused confirmation and short workflows.
- Slideover for contextual details and editing without losing the current screen.
- Dropdown for compact contextual actions.
- Command palette for fast navigation and common commands.
- Split view for explorer + detail/editor workflows.
- Background Task Center for long-running operations.

Do not place complex workflows into tiny modal dialogs. Use a dedicated page or slideover when more space is needed.

## 5.9. Responsive desktop behavior

Although Windows desktop is the first target:

- Support resizing and minimum window dimensions.
- Avoid hard-coded layouts that break at smaller widths.
- Sidebar may collapse.
- Bento grids must reflow.
- Tables should provide horizontal scrolling or column visibility options where appropriate.
- Dialogs and slideovers must remain within the visible work area.

---

# 6. Global application workflows

## 6.1. Module registration

Each module should provide metadata and a controlled integration surface:

- Stable module ID.
- Display name.
- Version.
- Icon identifier.
- Navigation entries.
- Required shared services.
- Startup policy.
- Capability requirements.
- Health/status reporting.
- Optional settings registration.

The shell should not need to know internal implementation details of a module.

## 6.2. Application startup

Recommended startup sequence:

1. Initialize logging.
2. Load and validate global configuration.
3. Initialize secure-storage adapter.
4. Initialize local metadata storage.
5. Initialize shared runtime services.
6. Register compiled modules.
7. Load module preferences and enabled state.
8. Start lightweight background checks.
9. Open the GPUI application shell.
10. Surface recoverable initialization errors in the UI.

Avoid blocking the first window on slow database connections, update checks or full system scans.

## 6.3. Global search

Global search may index:

- Registered projects.
- Database connection profiles (names only; never secrets).
- Tasks.
- Downloaded artifacts.
- Settings.
- Available commands.
- Module navigation items.

Search results must respect module permissions and avoid revealing secret values.

## 6.4. Notifications

Provide a shared notification model:

- Information.
- Success.
- Warning.
- Error.
- Action required.

Notifications should link to the relevant task or module view where possible.

Avoid repeatedly notifying the user about unchanged conditions.

---

# 7. Configuration and local data

## 7.1. Configuration design

Use typed configuration with:

- Global application settings.
- Per-module settings.
- Per-project settings.
- Per-provider settings.
- Per-environment settings.

Suggested logical layout:

```text
config/
  app
  appearance
  modules/
    data-manager
    app-manager
    windows-care
    license-center
  projects/
    <project-id>
  providers/
    <provider-id>
```

Actual filesystem paths should follow the conventions of the existing template and Windows application-data guidelines.

## 7.2. Configuration requirements

- Validate on load.
- Provide safe defaults.
- Version the configuration schema.
- Migrate older configuration versions explicitly.
- Preserve unknown fields where practical during migration.
- Never store plaintext credentials in ordinary configuration files.
- Provide import/export with secret redaction by default.
- Show the effective resolved path for project and staging settings.

## 7.3. Local persistence

Separate:

- User preferences.
- Module metadata.
- Task history.
- Project registry.
- Download metadata.
- Operational logs.
- Secret storage.

Choose persistence technologies based on the existing template and data needs. Do not introduce multiple databases without a clear reason.

## 7.4. Secret management

- Use Windows Credential Manager or another supported OS-backed secure store through an abstraction.
- Store references/identifiers in ordinary configuration, not raw secrets.
- Redact credentials from logs, error messages and exports.
- Provide explicit secret replacement and deletion workflows.
- Never reveal saved secrets by default.

---

# 8. Downloads, releases and application updates

This is a shared capability used by the desktop application and App Manager.

## 8.1. Update source abstraction

Initial source:

- GitHub Releases.

Future-compatible sources:

- HTTPS-hosted release manifests.
- Private release endpoints.
- Local package repositories.
- Other providers through adapters.

Do not hard-code GitHub assumptions into the update engine.

## 8.2. Release metadata

Represent at least:

- Product/package ID.
- Version.
- Release channel.
- Target operating system.
- CPU architecture.
- Package format.
- Download URL.
- Published checksum, if available.
- Signature metadata, if available.
- Release notes.
- Minimum compatible version, if applicable.

## 8.3. Update lifecycle

```text
Check
  ↓
Compare installed and available versions
  ↓
Show release notes and package details
  ↓
User approves download
  ↓
Download
  ↓
Verify source and integrity
  ↓
Prepare update
  ↓
Install / switch version
  ↓
Health check
  ↓
Success or recovery
```

Do not combine all stages into one opaque action.

## 8.4. Update policy

Support:

- Manual check.
- Check on application launch.
- Configurable periodic check.
- Stable channel initially.
- Additional channels only when implemented and documented.

Automatic update checks do not mean automatic installation. Installation policy must be explicit and configurable.

## 8.5. Download manager UI

Display:

- File/package name.
- Source.
- Version.
- Destination.
- Download size where known.
- Progress.
- Transfer speed where available.
- Status.
- Verification status.
- Error and retry action.

Support cancellation and safe retry.

---

# 9. Security, permissions and safety

## 9.1. Security baseline

- Least privilege.
- No default Administrator execution.
- Secure secret storage.
- Input validation.
- Safe path handling.
- No arbitrary command execution exposed to modules.
- Structured and redacted logging.
- Explicit confirmation for destructive actions.
- Download verification.
- Dependency and release hygiene.

## 9.2. Destructive operation UX

Before an operation that deletes, overwrites, restores, migrates or changes system configuration, show:

- What will be affected.
- Source and destination.
- Whether the operation is reversible.
- Whether a backup exists or is required.
- Required permissions.
- A clear confirmation action.

For high-impact operations, require a second confirmation or typed confirmation when appropriate.

## 9.3. Backup and restore safety

- Validate backup integrity where possible.
- Show backup source, destination, timestamp and size.
- Do not restore over a live target without an explicit plan.
- Prefer restore to a new target or a preview where supported.
- Record operation results.
- Do not report success until the provider confirms completion.

---

# 10. Migration from existing applications

## 10.1. Migration objective

Consolidate the user experience while preserving proven functionality from:

- `tm-data-manager`
- `tm-app-manager`
- `tm-win-care`

Do not rewrite all three projects blindly.

## 10.2. Required audit before migration

For each existing project:

1. Inspect repository structure and current branch.
2. Inspect Cargo manifests and lockfiles.
3. Identify actual working features.
4. Identify incomplete or duplicated features.
5. Identify configuration formats and stored data.
6. Identify external commands, system APIs and provider dependencies.
7. Identify existing tests and build scripts.
8. Record known defects and limitations.
9. Identify reusable domain logic.
10. Map each capability to its new module.

Produce a migration inventory before moving code.

## 10.3. Migration matrix

Create a document with columns:

| Existing project | Existing capability | Current status | New module/crate | Migration action | Verification |
|---|---|---|---|---|---|
| tm-data-manager | To be audited | Unknown until inspected | Data Manager | Reuse/refactor/rewrite | Test evidence |
| tm-app-manager | To be audited | Unknown until inspected | App Manager | Reuse/refactor/rewrite | Test evidence |
| tm-win-care | To be audited | Unknown until inspected | Windows Care | Reuse/refactor/rewrite | Test evidence |

Do not invent current feature status. Populate the matrix from repository evidence.

## 10.4. Migration rules

- Preserve working business logic where practical.
- Adapt UI to the shared GPUI shell.
- Remove duplicate implementations only after parity is verified.
- Keep data/config migration backward-compatible where practical.
- Do not delete old projects or data during the initial migration.
- Do not copy unused files, build artifacts or generated output into the new repository.
- Do not introduce dependencies from the old app's UI framework if they are no longer needed.
- Record breaking changes and migration instructions.

## 10.5. Cutover

A module is ready to replace its old application only when:

- Its core tests pass.
- Its important user workflows are verified.
- Existing user data/configuration can be migrated or intentionally retained.
- Error and recovery paths are tested.
- The new UI exposes all required operations.
- No critical regression remains.
- The old app can remain available during a transition period.

---

# 11. Implementation phases

## Phase 0 — Repository and template audit

Deliverables:

- Inspect the existing GPUI template.
- Inspect all three source applications.
- Record template versions and constraints.
- Produce the migration inventory.
- Produce architecture decision records.
- Confirm build and test commands.

Do not begin broad feature rewrites before this audit.

## Phase 1 — Desktop foundation

Implement:

- Workspace and application shell using the existing GPUI template.
- Custom titlebar and window controls.
- Sidebar, topbar and statusbar.
- Dark / Light / System themes.
- Square, borderless design tokens.
- Shared GPUI component library.
- Configuration and logging.
- Module registry.
- Global task and notification infrastructure.
- Basic settings.

Acceptance criteria:

- App launches without a console window in normal production mode.
- UI is fully native GPUI.
- No rounded components or decorative borders in the shared design system.
- Theme persists across restarts.
- Modules can register navigation entries.
- UI remains responsive during background work.

## Phase 2 — App Manager integration

Implement the App Manager core and UI:

- Project registry.
- Project path settings.
- DEV / STAGING / PROD.
- Build profiles.
- Process controls.
- Port checks.
- Logs.
- Release management.
- Download and update integration.
- Safe rollback workflow where supported.

Acceptance criteria:

- DEV and PROD do not overwrite each other.
- Staging path is configurable and defaults according to the established project rule.
- Build target and output are shown before execution.
- Long-running builds do not block the UI.
- Start/stop/restart status is confirmed by process state, not optimistic UI assumptions.

## Phase 3 — Data Manager integration

Implement:

- Connection profiles.
- Provider adapters.
- Connection test.
- Database/schema/collection explorer.
- Data inspection.
- Import/export.
- Backup/restore.
- Migration workflow.
- Credential references via secure storage.

Acceptance criteria:

- A failed connection is reported with a useful error.
- Secrets are never displayed in logs.
- Destructive data actions require confirmation.
- Provider-specific behavior remains behind adapters.

## Phase 4 — Windows Care integration

Implement:

- System overview.
- Resource monitoring.
- Installed software.
- Startup inspection.
- Service inspection.
- Disk and network diagnostics.
- Cleanup preview.
- Supported repair workflows.
- Privileged helper only where required.

Acceptance criteria:

- Read-only monitoring works without elevation.
- Every modifying operation clearly explains its impact.
- No unsafe “one-click optimization” that disables essential protections.
- Results and failures are recorded.

## Phase 5 — License Center

Implement:

- Windows edition and activation status.
- Office product/version information.
- Supported license status.
- Diagnostics and legitimate troubleshooting guidance.

Acceptance criteria:

- Status comes from supported system interfaces.
- Sensitive values are masked.
- No unauthorized activation or bypass features exist.

## Phase 6 — Shared file, task and update experience

Complete:

- Download Center.
- Update Center.
- Task Center.
- File Manager.
- Global search.
- Notification center.
- Operation history.

Acceptance criteria:

- Tasks from each module use the shared task model.
- Downloads expose source and verification state.
- Updates have explicit check/download/verify/install stages.
- Failure and cancellation states are accurate.

## Phase 7 — Hardening and release

Implement:

- Installer/package.
- Version metadata.
- Update manifest and release workflow.
- Windows signing strategy where available.
- Crash/error reporting policy.
- Backup and recovery checks.
- Performance and memory checks.
- Security review.
- Full regression suite.
- User documentation.

Acceptance criteria:

- Clean install and upgrade are verified.
- Existing configuration migration is tested.
- Failed update recovery is tested.
- No secrets are included in release artifacts.
- Production build does not open an unwanted console window.
- All critical module workflows pass.

---

# 12. Testing and quality gates

## 12.1. Test layers

- Unit tests for domain logic.
- Provider adapter tests.
- Filesystem and path-safety tests.
- Configuration migration tests.
- Task lifecycle tests.
- Integration tests for module use cases.
- GPUI view tests where supported by the selected version.
- Windows integration tests for platform-specific behavior.
- End-to-end smoke tests for key user workflows.

## 12.2. Required scenarios

### App Manager

- Register and edit a project.
- Configure project and staging paths.
- Build DEV and PROD independently.
- Detect a port conflict.
- Start and stop an application.
- Detect unexpected process exit.
- Download and verify a release.
- Handle failed update without losing the current installation.

### Data Manager

- Add and test a connection.
- Handle unavailable database.
- Browse available data.
- Export data.
- Create and validate backup.
- Restore to a safe target.
- Handle interrupted migration safely.

### Windows Care

- Read system information without elevation.
- Show resource usage.
- Preview cleanup targets.
- Cancel a supported operation.
- Handle denied elevation.
- Report unsupported Windows capabilities.

### License Center

- Display supported Windows status.
- Display Office information when available.
- Handle missing or unsupported status sources.
- Redact sensitive information.

### Shared shell

- Switch modules.
- Change theme.
- Search navigation and projects.
- Open modal and slideover.
- View task progress.
- Recover from a module initialization failure.
- Resize the window.

## 12.3. Quality gates

A phase is not complete because the UI looks finished.

Require:

- `cargo fmt --check`
- `cargo clippy` with project policy
- `cargo test`
- Relevant Windows target build
- Integration tests
- Manual smoke-test evidence for system-changing workflows
- Updated documentation

Use the exact commands and feature flags defined by the actual template and workspace.

---

# 13. Performance and operational requirements

- Keep the UI responsive under normal load.
- Avoid unnecessary polling.
- Prefer event-driven updates where practical.
- Throttle high-frequency system metrics.
- Use bounded channels/queues for high-volume events.
- Avoid unbounded in-memory logs.
- Paginate or virtualize large tables and logs where supported.
- Do not load every database record or every project artifact into memory.
- Cancel background work when safe and appropriate.
- Expose task progress and resource-heavy operations.
- Ensure module failures do not crash the entire application where isolation is practical.

---

# 14. Documentation deliverables

The implementation must maintain:

```text
docs/
├── README.md
├── architecture/
│   ├── SYSTEM-OVERVIEW.md
│   ├── WORKSPACE-STRUCTURE.md
│   ├── MODULE-CONTRACTS.md
│   ├── EVENT-MODEL.md
│   └── ADR/
├── design-system/
│   ├── DESIGN-PRINCIPLES.md
│   ├── TOKENS.md
│   ├── COMPONENTS.md
│   └── GPUI-PATTERNS.md
├── modules/
│   ├── DATA-MANAGER.md
│   ├── APP-MANAGER.md
│   ├── WINDOWS-CARE.md
│   ├── LICENSE-CENTER.md
│   ├── DOWNLOADS-UPDATES.md
│   └── TASK-CENTER.md
├── security/
│   ├── SECURITY-BASELINE.md
│   ├── PRIVILEGED-HELPER.md
│   └── SECRET-STORAGE.md
├── operations/
│   ├── BUILD.md
│   ├── RELEASE.md
│   ├── UPDATE.md
│   └── TROUBLESHOOTING.md
└── migration/
    ├── MIGRATION-INVENTORY.md
    └── DATA-CONFIG-MIGRATION.md
```

Each module document must describe:

- Purpose and boundaries.
- User workflows.
- Domain models.
- Use cases.
- Public interfaces.
- Configuration.
- Provider integrations.
- Events and task behavior.
- Error handling.
- Security requirements.
- Tests and acceptance criteria.

---

# 15. AI implementation instructions

The coding agent must follow these instructions.

## 15.1. Before coding

1. Inspect the actual GPUI template and follow its conventions.
2. Inspect all three existing applications.
3. Identify reusable code and current behavior.
4. Record actual dependency versions.
5. Create a migration inventory.
6. Propose the workspace changes before moving large amounts of code.
7. Identify platform-specific and privileged operations.
8. Identify existing user data/configuration that must be preserved.

Do not assume the previous architecture proposal matches the current repository exactly.

## 15.2. During implementation

- Work in small, verifiable phases.
- Keep the application compiling after each meaningful change.
- Do not generate empty placeholder modules and report them as implemented.
- Do not replace working logic with static demo data.
- Do not claim an operation succeeded before the underlying provider/process confirms it.
- Do not put long-running work on the UI thread.
- Do not add a second UI framework.
- Do not introduce a WebView.
- Do not silently change the GPUI version.
- Do not use rounded corners or decorative borders.
- Do not store secrets in plaintext.
- Do not add unsafe system optimization shortcuts.
- Keep module contracts and docs synchronized with code.

## 15.3. Completion reporting

At the end of each phase, report:

- Files created or changed.
- Features actually implemented.
- Features still incomplete.
- Commands executed.
- Build/test results.
- Known limitations.
- Data/configuration migration impact.
- Next recommended task.

Use evidence from the repository and test output. Never mark a feature complete based only on a screen or placeholder.

---

# 16. Initial implementation priorities

Prioritize in this order:

1. Audit the GPUI template and all three source repositories.
2. Establish the workspace and shared GPUI shell.
3. Implement design tokens and square/borderless component primitives.
4. Implement module registry and navigation.
5. Implement shared task, event, logging and configuration infrastructure.
6. Migrate App Manager core workflows.
7. Migrate Data Manager core workflows.
8. Migrate Windows Care read-only diagnostics first, then safe modifying workflows.
9. Implement License Center.
10. Complete download/update, file and task experiences.
11. Harden, test, package and document.

The first visible milestone should be a real, navigable GPUI shell with functioning module entry points and shared infrastructure—not a static mock dashboard.

---

# 17. Final product definition

**TM System Manager** is one native Rust + GPUI desktop application with independently maintainable modules for:

- Data management.
- Application lifecycle management.
- Windows maintenance and diagnostics.
- Windows/Office license information.
- Shared files, downloads, updates and background tasks.

Its design language is:

**Linear Flat Glassmorphism & Bento UI — Square / Flat Metro — Borderless — Dark / Light.**

The architectural rule is:

> **One application experience, shared infrastructure, independent domain modules, and no unnecessary coupling.**

The implementation must reuse the user's existing GPUI template and migrate existing applications based on repository evidence, preserving working functionality and user data.
