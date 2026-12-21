# GPUI Desktop Template — Feature Parity with `tm-dioxus-desktop-template`

Ngày: 2026-12-18
Tham chiếu: `D:\Applications\tm-dioxus-desktop-template`
Trạng thái: **ĐÃ TRIỂN KHAI** — titlebar, notifications, settings, i18n (EN/VI cho toàn bộ màn hình, dialog, toast, notification, component showcase), download/update/task thật, icon/installer, About modal, account slideover, sidebar mode (expanded/rail/hidden), accent color, border radius, command palette (Ctrl/Cmd+K), window state persistence (`services/window_state.rs`), context menu chuột phải đã có.

Cập nhật 2026-12-19 (theo yêu cầu kiểm tra lại parity):
- Titlebar dùng chung 42px cho cả 3 OS, màu theo `Theme` (light/dark + accent), đủ brand + version, Search, Notifications (badge), Settings (mở slideover Settings), Account, minimize / maximize-restore / close, menu chuột phải Minimize / Maximize|Restore / Close. Trạng thái maximize lấy từ `window.is_maximized()` và cập nhật qua `observe_window_bounds`.
- Thêm `src/components/icons.rs`: pack 44 icon Lucide (SVG nhúng từ `dioxus-icons`), render bằng `gpui::svg().data(...)` và tô màu theo theme/accent; `widgets.rs` có thêm các helper `*_with_icon` và `icon_button`.
- Icon được dùng ở titlebar, sidebar (nav + footer), header, nút hành động chính của Overview/Downloads/Updates/Resources/Notifications/Account và thẻ Application trong Settings.
- Settings slideover có thêm thẻ Application (version, About, Open Updates) và sửa lỗi tràn ngang của `setting_switch_row`/`caption` trong panel 420px.
- Bổ sung parity settings (2026-12-19): `Settings` có thêm `cache_quota_mb` (mặc định 512), `logs_max_files` (7), `logs_max_file_mb` (10), `update_provider`, `github_repo`, `manifest_url`, `trusted_public_key` (mặc định lấy từ `trusted_key`), `ask_before_install` (mặc định bật).
- Settings slideover có thẻ Storage với giới hạn cache/log và cặp nút Cancel/Save: Save giữ giá trị hiện tại và đóng panel; Cancel khôi phục snapshot lúc mở panel (gồm theme, accent, ngôn ngữ, concurrency, kênh cập nhật và nội dung các ô update) rồi lưu lại.
- Updates screen có thẻ "Check settings": chọn provider (GitHub Releases / Signed manifest URL), ô nhập GitHub repo, manifest URL, khóa công khai Ed25519 (có kiểm tra hợp lệ và báo lỗi), công tắc Ask before installing. `start_update_check` và `begin_install` dùng các giá trị này thay vì hardcode.
- Khác biệt còn lại so với Dioxus: GPUI lưu settings ngay khi đổi (live apply) và chỉ dùng snapshot để Cancel; Dioxus giữ draft riêng và chỉ áp dụng khi Save. Danh sách provider của Dioxus có thêm `emerald` accent (GPUI dùng indigo/blue/green/rose/amber) và màn Updates của GPUI vẫn dùng fixture demo cho trạng thái hiển thị.

Cập nhật 2026-12-20 (bố cục): Overview bỏ thẻ Quick actions (các nút trùng với sidebar/màn hình khác); sidebar bỏ khối logo + tên ứng dụng trùng với titlebar; slideover bắt đầu dưới titlebar (không che titlebar), header và footer cố định, chỉ body cuộn (Settings có footer Cancel/Save cố định).

Cập nhật 2026-12-20 (kiểm tra và hoàn thiện):
- Account slideover là chức năng thật: port `services/account.rs` từ Dioxus (một tài khoản mỗi máy trong `<data>/account.json`, salt ngẫu nhiên + SHA-256, test register/login/profile/password). Panel có tab Register / Sign in / Profile / Change password, lỗi i18n, avatar chữ cái đầu, nút Sign out và toast. `TextInput` có thêm chế độ masked cho ô mật khẩu.
- Sửa lỗi hiển thị: đường dẫn Settings file trong thẻ Storage bị tràn ngang (dùng truncate + ellipsis trong `card::status_row`); thông báo khóa công khai ở Updates bị lặp câu; bổ sung 2 key i18n còn thiếu (`downloads.queue_demo`, `showcase.badge_danger`) từng hiện raw key trên UI.
- Đã xem trực tiếp trên exe debug: icon pack, Storage card, Cancel khôi phục giá trị, lỗi khóa Updates, Account panel (mask, lỗi mismatch), maximize/restore icon. Chưa chạy được luồng đăng ký thành công trong môi trường này vì app không tạo được thư mục dữ liệu (access denied); phần lưu file được kiểm chứng bằng unit test.
- Cập nhật 2026-12-20 (showcase): màn Components đã bổ sung các phần còn thiếu: File & folder dialogs (dùng `prompt_for_paths` / `prompt_for_new_path` của GPUI), Icons grid (16 icon Lucide), Fields with hints and errors (ô Display name, Email có kiểm tra lỗi, checkbox, radio group), Accordion, Spinner/skeleton/empty state/error state, Avatar/chip/divider, Breadcrumb & pagination, Stepper/timeline/rating. Các thành phần demo nâng cao của Dioxus vẫn chưa port: Tree menu kéo thả, DatePicker, Combobox, Carousel, ColorPicker, CodeBlock, FilePreview, Modal/Drawer riêng, Textarea nhiều dòng, ProgressRing.

---

## 1. Mục tiêu

Đưa template GPUI (`D:\Applications\tm-gpui-desktop-template`) lên cùng mặt bằng tính năng với bản Dioxus:

1. Custom titlebar tự vẽ trên **cả 3 nền tảng** (Windows không còn dùng titlebar gốc).
2. Notifications slideover (open từ bell trên titlebar).
3. Profile / account menu (bell + avatar popover).
4. Settings đầy đủ: theme (System/Light/Dark), **Language selector**, update channel, provider, download concurrency, auto-check / auto-download.
5. Dark mode hoạt động cho toàn bộ UI mới.
6. i18n đầy đủ: mọi chuỗi tĩnh của app có bản EN + VI, đổi ngôn ngữ là dịch ngay + persist.
7. Download **thật** (HTTP, `.part` staging, resume, SHA-256, song song có giới hạn, persist state).
8. Update **thật** (fetch manifest, chữ ký Ed25519, SemVer, rollout gating, verify asset, chạy installer) + CLI ký manifest.
9. Build có **icon/logo** (exe Windows nhúng icon), script build icon, đóng gói portable ZIP + Inno Setup installer.
10. Terms of Service + Security Policy (dialog có nội dung đầy đủ EN/VI, vào từ sidebar footer).

## 2. Phạm vi giữ nguyên (không đụng)

- GPUI pin `gpui = 0.3.0`, `gpui_platform = 0.3.0`. Không nâng, không fork.
- Nhận diện riêng của GPUI template: app id `TM-GPUI-Desktop-Template` (ProjectDirs `com`/`TM`), exe `tm-gpui-desktop-template.exe`, sản phẩm "TM GPUI Desktop".
- `services/storage.rs` (measure/report/plan/execute cleanup) — giữ hành vi và test.
- 30 test hiện có phải vẫn pass. `components/` hiện có (card, dialog, popover, slideover, toast, tooltip, input, widgets, batch, theme) dùng lại, không viết song song.
- Scripts build/check/clean/dev hiện có giữ nguyên contract.
- Không tạo git repo. Mọi thay đổi trực tiếp trên working tree hiện tại.

---

## 3. Bằng chứng API đã kiểm chứng trên `gpui 0.3.0` (vendored sources)

Quyết định titlebar/icon/dialog dựa trên source đã đọc, không dựa trên trí nhớ:

| Kết luận | Bằng chứng |
|---|---|
| `TitlebarOptions.appears_transparent = true` **ẩn titlebar gốc trên Windows** | `gpui_platform_windows-0.3.0/src/window.rs:487-491` → `hide_title_bar = titlebar.appears_transparent` |
| Still có viền resize + shadow sau khi ẩn | `gpui_platform_windows-0.3.0/src/events.rs` `WM_NCCALCSIZE` (dòng ~785) tự tính frame thickness; chỉ bỏ khi `!hide_title_bar` |
| Vùng caption drag / nút Min-Max-Close bản đồ đúng hit-test Windows | `div().window_control_area(WindowControlArea::{Drag,Min,Max,Close})` (`gpui-0.3.0/src/elements/div.rs:772,1303` → `insert_window_control_hitbox`) → `HTCAPTION / HTMINBUTTON / HTMAXBUTTON / HTCLOSE` (`gpui_platform_windows-0.3.0/src/events.rs:978-1044`) → Snap Layouts + Aero snap vẫn hoạt động |
| Nút điều khiển: `minimize_window()`, `zoom_window()`, `remove_window()`, `is_maximized()` | `gpui-0.3.0/src/window.rs:7670, 3683, 3039, 3136` |
| Linux client-side decorations | `WindowDecorations::Client` (`gpui-0.3.0/src/platform.rs:871`) + `Window::request_decorations` (`window.rs:3141`) — template đã dùng |
| Icon cửa sổ/taskbar Windows lấy từ **icon nhúng trong exe** | `gpui_platform_windows-0.3.0/src/platform.rs:1741 load_icon()` → `LoadImageW(GetModuleHandleW(None), PCWSTR(1), LR_DEFAULTSIZE\|LR_SHARED)` ⇒ bắt buộc `build.rs` + `winresource` |
| File/folder picker không cần crate ngoài | `AppContext::prompt_for_paths(PathPromptOptions { files, directories, multiple, prompt }) -> oneshot::Receiver<Result<Option<Vec<PathBuf>>>>` |
| Bridge luồng nền → UI | `AsyncApp` (`gpui-0.3.0/src/app/async_context.rs`) có `update(&self, f: impl FnOnce(&mut App) -> R)`; `BackgroundExecutor::spawn` yêu cầu `Future + Send` |
| Dark mode đọc được từ Windows, không ép được | `Window::appearance()` (`window.rs:3613`) + `observe_window_appearance()` (`window.rs:2976`, bản view-scoped `app/context.rs:440`); Windows detect qua `UISettings` foreground (`gpui_platform_windows-0.3.0/src/util.rs:157-174`) và `WM_SETTINGCHANGE` = `ImmersiveColorSet` (`events.rs:1244-1268`). `App::set_window_appearance` **no-op ngoài macOS** (`app.rs:2063-2075`, 0 match trong Windows impl) ⇒ template sơn theme riêng (đã làm), chỉ cần theo dõi change để `cx.notify()` |
| Không có cửa sổ popup con trên Windows | `WindowKind::AnchoredPopup` → `PopupNotSupportedError` (`gpui-0.3.0/src/platform.rs:3080`; `gpui_platform_windows-0.3.0/src/window.rs:452-456`) ⇒ overlay trong cửa sổ |
| Asset source mặc định rỗng | `Application::with_platform` → `Arc::new(())` (`gpui-0.3.0/src/app.rs:248-252`); `impl AssetSource for ()` trả `None` (`assets.rs:21-29`) ⇒ `img("assets/…")` không chạy nếu không tự viết `AssetSource` |
| File picker là futures oneshot | `prompt_for_paths` trả `futures::channel::oneshot::Receiver`, **không** phải gpui `Task` ⇒ `.await` bên trong `cx.spawn` |
| GPUI **không có tokio** | dependency tree của `gpui 0.3.0`: `futures 0.3.34`, `async-channel 2.5`, `gpui_http_client`, `jiff`, `image`, `url`, `rand`, `anyhow` — không có `tokio` ⇒ **không** copy `tokio::sync::broadcast` của Dioxus |
| Không có `HttpClient` mặc định | `NullHttpClient` (`gpui-0.3.0/src/app.rs:251`, `:3898` bail) ⇒ HTTP trong services đi `ureq` trực tiếp, không qua `cx.http_client()` |

Kết luận titlebar: **tự vẽ trên Windows**, một component dùng chung cho mọi OS.

---

## 4. Kiến trúc module mới

```
tm-gpui-desktop-template/
├── build.rs                          # MỚI: nhúng icon + version metadata (Windows)
├── assets/icons/{icon-source.png,icon.png,icon.ico}
├── installer/windows.iss             # MỚI
├── keys/update-signing.{key,pub}     # MỚI
├── scripts/{build-icons.ps1,package.ps1,update-tool.ps1}   # MỚI
├── src/
│   ├── i18n.rs                       # MỚI: t(lang, key)
│   ├── app.rs                        # sửa: titlebar, slideover notifications, dialog pháp lý, i18n, services thật
│   ├── main.rs                       # sửa: appears_transparent, window decorations, init services
│   ├── components/
│   │   ├── titlebar.rs               # viết lại: 1 bar dùng chung 3 OS
│   │   └── (dialog|slideover|popover|toast|widgets|card|batch)  # dùng lại
│   └── services/
│       ├── storage.rs                # mở rộng AppPaths: +downloads (+ensure_*)
│       ├── settings.rs               # mở rộng Settings: +Language, +cấu hình update
│       ├── download.rs               # MỚI (port từ Dioxus download.rs)
│       ├── update.rs                 # MỚI (port từ Dioxus update.rs)
│       ├── tasks.rs                  # MỚI (port từ Dioxus tasks.rs)
│       ├── trusted_key.rs            # MỚI
│       ├── release_tool.rs           # MỚI (keygen / sign-manifest / sign-asset)
│       ├── resources.rs              # giữ (demo, ghi rõ trong docs)
│       ├── downloads.rs              # XOÁ (simulated)
│       ├── updates.rs                # XOÁ (simulated)
│       └── batch.rs                  # XOÁ, thay bằng tasks.rs
```

Xoá `services/downloads.rs`, `services/updates.rs`, `services/batch.rs` (và test của chúng) thay vì giữ hai bản song song: cùng một khái niệm, hai implementation trong một template sẽ làm template khó dùng. Hành vi reusable (`validate_download_url`, `sanitize_filename`) đã tồn tại đầy đủ hơn trong `services/download.rs` (bản port).

---

## 5. Custom titlebar (một component, mọi OS)

Cấu trúc (`components/titlebar.rs` viết lại):

```
[■] TM GPUI Desktop  v0.1.0                 [bell] [account]   [—] [□/❐] [✕]
|<------------- WindowControlArea::Drag ------------->|          Min  Max  Close
```

- Toàn bộ bar: `div().window_control_area(WindowControlArea::Drag)` → Windows map `HTCAPTION` (drag, double-click maximize, Snap); macOS dùng `app_owns_titlebar_drag` sẵn có; Linux dùng `WindowDecorations::Client` + drag mặc định của server-side decorations (không gọi `start_window_move` trên Linux để tránh double-handling — giữ như ghi chú trong `docs/WINDOW_MANAGEMENT.md`).
- Chuông bell, avatar, 3 nút cửa sổ và mọi element có click: `window_control_area(WindowControlArea::Drag)` **không** đặt lên chúng; các nút đặt trong vùng không-hit-test, và gọi `cx.stop_propagation()` ở mouse-down (pattern template đã dùng cho nút Linux).
- Nút: minimize → `window.minimize_window()`; maximize/restore → `window.zoom_window()` (glyph đổi theo `window.is_maximized()`); close → `window.remove_window()`. Ba nút này là element tự vẽ, hoạt động trên cả 3 OS.
- `main.rs`: `appears_transparent: true` cho mọi OS (macOS giữ native traffic-light buttons: bar tự vẽ chỉ thêm brand/bell/account, không tự vẽ nút macOS). Linux vẫn `WindowDecorations::Client`.
- Brand mark: **chữ + khối màu tự vẽ bằng `div`** (ký tự "TM" trong ô bo góc) — **không** dùng `img()`. Lý do đã kiểm chứng: `Application::with_platform` đặt asset source mặc định là `()` (`gpui-0.3.0/src/app.rs:248-252`), `img("assets/...")` rơi vào `Resource::Embedded` → `asset_source.load()` trả `None` (`gpui-0.3.0/src/assets.rs:21-29`, `elements/img.rs:642`) ⇒ muốn hiển thị PNG phải tự viết `impl AssetSource` + `Application::with_assets(...)`: thêm code không ai yêu cầu. Bản Dioxus cũng **không** có logo trong titlebar (`components.rs:96-151`: chỉ DragRegion + actions + window controls). Icon thật của app nằm ở exe/taskbar (mục 12).
- Account popover: GPUI 0.3.0 **từ chối** `WindowKind::AnchoredPopup` trên Windows (`platform.rs:3080`, `gpui_platform_windows-0.3.0/src/window.rs:452-456` `PopupNotSupportedError`) ⇒ menu account dùng `components/popover.rs` hiện có (overlay trong cùng cửa sổ), không mở window con.

Version trong titlebar = `env!("CARGO_PKG_VERSION")` (đã có `APP_VERSION`).

Đã làm thêm: nút collapse sidebar (sidebar mode), persist kích thước/vị trí/maximized của cửa sổ, command palette và context menu chuột phải trên vùng nội dung. Không làm: menu ngữ cảnh riêng trên titlebar, drag vùng menu/input phức tạp ngoài các nút trên.

## 6. Notifications slideover

- Thêm `SlideoverKind::Notifications` (template đã có cơ chế `SlideoverKind` + `deferred` + `occlude` + Escape).
- Bell trên titlebar → toggle slideover; badge hiển thị số notification chưa đọc.
- Nguồn notification: (a) 3 mục mẫu i18n khi app khởi động; (b) các sự kiện service thật đẩy vào (download xong, update found, update installed, settings saved).
- Actions: "Mark all read", "Clear" (persist trong settings state của phiên; không cần file riêng).

## 7. Profile / account menu

- Avatar trên titlebar → `popover` (component đã có): tên user + device seed, mục **Profile**, **Settings** (chuyển sang màn Settings), **Sign out**.
- Profile/Sign out là hành động demo (toast EN/VI) — **giống hệt** Dioxus (`components.rs:85,92` "Account profile (demo)" / "Signed out (demo)"). Không bịa auth.

## 8. Settings + dark mode

`services/settings.rs` mở rộng (giữ `sanitized()`, `load_or_default`, atomic tmp+rename):

```rust
pub enum Language { English, Vietnamese }          // #[serde(rename_all = "lowercase")]
pub enum UpdateProvider { GithubReleases, SignedManifest }  // #[serde(rename_all = "snake_case")]
pub enum Channel { Stable, Beta, Preview }         // thêm Preview (Dioxus có 3 kênh)

pub struct Settings {
    // giữ nguyên: theme, channel, max_concurrent_downloads, auto_check_updates, auto_download_updates
    pub language: Language,                 // default English
    pub provider: UpdateProvider,           // default GithubReleases
    pub github_repo: String,                // default "tm-team/tm-gpui-desktop-template"
    pub manifest_url: String,               // default ""
    pub trusted_public_key: String,         // default trusted_key::DEFAULT_TRUSTED_PUBLIC_KEY
}
```

Quy tắc tương thích JSON (bài học từ Dioxus: đổi tên variant âm thầm làm settings cũ rơi về default):

- Variant cũ giữ nguyên tên serde (`system/light/dark`, `stable/beta`) → `settings.json` đang có vẫn đọc đúng.
- Field mới có `#[serde(default)]` → file cũ thiếu field vẫn load.
- Variant mới dùng `snake_case` rõ ràng (`github_releases`, `signed_manifest`) và **không đổi tên về sau**.

Settings screen (đã có ở `app.rs:2052`) thêm:

- **Language** segmented control (English / Tiếng Việt) — đổi là dịch ngay toàn UI + persist.
- Update channel (Stable/Beta/Preview), provider + repo/manifest URL, trusted public key, auto-check, auto-download, concurrency slider (đã có).
- Theme (đã có) — áp cho các UI mới (titlebar, notifications, dialog pháp lý) qua `Theme` hiện tại; dark mode không cần việc mới ngoài dùng đúng token.

## 9. i18n

`src/i18n.rs` mô hình Dioxus (`t(lang, key)`), một bảng phẳng:

```rust
pub fn t(lang: Language, key: &str) -> String   // thiếu key -> trả chính key (dễ debug)
```

- Nhóm key: `nav.*`, `title.*`, `header.*`, `status.*`, `account.*`, `settings.*`, `notif.*`, `downloads.*`, `updates.*`, `resources.*`, `components.*`, `terms.title|description`, `security.title|description`, `common.*` (Save/Cancel/Close/Retry…).
- Dịch **mọi** chuỗi tĩnh trong `app.rs` (sidebar 6 màn + subtitle, header, status bar, nhãn màn, dialog, toast, nút, placeholder) và trong `components/titlebar.rs`.
- Test: mọi key xuất hiện ở cả 2 ngôn ngữ (so sánh tập key), và `t(Vietnamese, "unknown.key") == "unknown.key"`.
- Số lượng ước tính ~120–150 key (Dioxus có 40; GPUI có nhiều màn/chrome hơn).

## 10. Terms of Service & Security Policy

Dioxus triển khai 2 modal dialog (`terms_open`, `security_open`) mở từ sidebar footer. GPUI làm cùng mô hình:

- Nút "Terms of Service" và "Security Policy" ở footer sidebar (kế version, bản Dioxus làm vậy).
- `DialogKind::Terms` và `DialogKind::Security` dùng `components/dialog.rs` hiện có: tiêu đề + mô tả nhiều dòng (EN/VI), nút Close, Escape đóng.
- Nội dung: điều khoản sử dụng template, phạm vi demo (profile/sign-out demo, resources demo data), hướng dẫn update ký tên, liên hệ. Không phải legal boilerplate chung chung — phải khớp những gì app thật sự làm.
- Không tạo "page" mới trong `Screen`: Dioxus dùng dialog, giữ parity về UX, không thêm màn hình rỗng.

## 11. Services thật (port từ Dioxus, không viết lại từ đầu)

Nguyên tắc port:

- Giữ logic đã kiểm chứng của Dioxus: `std::thread` + `ureq` blocking worker, mutex poisoning convention `unwrap_or_else(|e| e.into_inner())`, `ChunkSize 64 KiB`, progress throttle 120 ms, `MAX_ATTEMPTS = 3`, https-only URL validation, sanitize filename (Windows reserved names), state persist JSON.
- Thay **đúng một lớp**: 3 `tokio::sync::broadcast` (download events, update-check events, update-install events) → `std::sync::mpsc` channel per event type. GPUI đọc trong `on_tick()` hiện có (500 ms) bằng `while let Ok(ev) = rx.try_recv()`, rồi `cx.notify()`. Lý do: (a) GPUI không có tokio; (b) dùng lại nhịp tick đã tồn tại ⇒ không thêm task/cross-thread `App` borrow, không panic surface khi app quit; (c) code ít hơn.
- `AppPaths` của GPUI thay `crate::paths::AppPaths` (thêm field `downloads` + `downloads_state_file()` + `ensure_downloads()`).
- `APPLICATION_ID` = `com.tm.gpui-desktop-template` (constant riêng của GPUI, manifest phải khớp).
- User-Agent = `TM-GPUI-Desktop-Template/<version>`; gom `now_unix()`, `USER_AGENT`, https-check vào một chỗ (Dioxus trùng lặp ở 2 file).

### `services/download.rs` (port `download.rs`, 1238 dòng)

`DownloadState` (Queued/Downloading/Paused/Completed/Failed/Cancelled), `DownloadRecord` (id, url, file_name, destination, downloaded, total, sha256, attempts, error, timestamps), `DownloadEvent::{Updated,Removed,Snapshot}`, `DownloadManager` với limiter slots + Condvar, `.part` staging + rename, resume qua `Range`, verify SHA-256, persist `downloads_state.json` + reconcile khi khởi động, `sha256_file`, `validate_https_url`, `file_name_from_url`, `sanitize_file_name`, `normalize_sha256`.

Màn Downloads (`app.rs`) thay `DownloadQueue` bằng `DownloadManager`: input URL (+ optional SHA-256 + optional destination qua `prompt_for_paths`), nút pause/resume/cancel/retry/clear finished, progress bar từ snapshot; bỏ `DEMO_DOWNLOAD_URLS`.

### `services/update.rs` (port `update.rs`, 1096 dòng)

`SemVer`, `ReleaseManifest`, `ReleaseAsset`, `canonical_manifest_bytes`, `verify_ed25519_hex`, `verify_manifest_signature`, `validate_manifest` (application_id, channel, min_version, rollout gating theo seed), `select_asset` (platform/arch), `validate_asset_descriptor`, `verify_asset_file`, `fetch_manifest`, `SignedManifestProvider`, `GithubReleasesProvider`, `check_for_update`, `plan_install` (msiexec `/passive`, NSIS `/S`), `PlatformInstaller`, `UpdateService::{check_in_background, install_in_background}`.

Màn Updates thay `UpdateManager`: nút "Check for updates", trạng thái `UpdateDecision::{UpToDate, UpdateAvailable(UpdateReady, rollout)}`, nút Download package (dùng `DownloadManager`), nút Install (verify lại chữ ký + chạy installer + toast kết quả). **Không** copy đoạn Dioxus tự-relaunch installer đang dở — GPUI hiển thị kết quả và hướng dẫn người dùng chạy installer.

### `services/tasks.rs` (port `tasks.rs`, 378 dòng)

`TaskManager` (MAX_PENDING_JOBS 64), `TaskState`, `TaskSnapshot`, `CancellationToken` — thay `services/batch.rs`. Màn Components/Batch panel gọi `TaskManager::submit/tick/snapshot`; xoá `DEMO_BATCH_TITLES` và timer tick tự sinh progress.

### `services/trusted_key.rs`

`DEFAULT_TRUSTED_PUBLIC_KEY` (hex) + `trusted_public_key()` đọc `option_env!("TM_UPDATE_PUBLIC_KEY")`.

## 12. Icon / logo / build / installer

- `assets/icons/`: **copy `icon-source.png` (121 KB) từ template Dioxus** để logo trùng bản Dioxus (đây là quyết định có thể đổi: nếu muốn logo khác thì thay file nguồn, script không đổi). `scripts/build-icons.ps1` sinh `icon.png` (256×256) + `icon.ico` (16,24,32,48,64,128,256, PNG entries).
- `scripts/build-icons.ps1`: port **nguyên logic** script Dioxus đã đọc — PowerShell + `Add-Type -AssemblyName System.Drawing`, HighQualityBicubic, tự viết ICO container (header 6 byte + 16 byte/directory entry, dimension 0 = 256). Không thêm tool ngoài.
- `build.rs`: giống Dioxus — `rerun-if-changed` 2 file icon, return sớm nếu `CARGO_CFG_TARGET_OS != windows`, `cargo:warning` nếu thiếu `icon.ico`, `winresource` set `FileDescription`/`ProductName` = "TM GPUI Desktop", `OriginalFilename` = `tm-gpui-desktop-template.exe`, `CompanyName` = TM, `FileVersion`/`ProductVersion` = `CARGO_PKG_VERSION`; lỗi compile chỉ warning (build không fail).
- `installer/windows.iss`: port từ Dioxus với **AppId GUID riêng** của GPUI, nhận `/DAppVersion`, `/DReleaseDir`, `/DOutputDir`, `/DAppExe`, `/DAppIcon` từ package.ps1, `OutputBaseFilename = TM-GPUI-Desktop-Setup-{Version}`; uninstall không đụng `%APPDATA%\TM`, `%LOCALAPPDATA%\TM`.
- `scripts/package.ps1`: port từ Dioxus (`-Version`, `-SkipBuild`, `-SkipPortable`, `-SkipInstaller`; đọc version từ `Cargo.toml`), ZIP `TM-GPUI-Desktop-{Version}-portable.zip` (exe + README + LICENSE), Inno fallback chain `ISCC_PATH` → PATH → 4 candidate đường dẫn. Khác biệt có chủ đích: GPUI lấy binary từ **`<project>/target/release`** (template GPUI không dùng `TM\BuildCache\...` như Dioxus), honour `CARGO_TARGET_DIR` nếu được set.
- `scripts/update-tool.ps1`: wrapper đặt `CARGO_TARGET_DIR` rồi `cargo run -- update-tool @args`, trả `$LASTEXITCODE` (như Dioxus, không đặt cache ngoài project).

## 13. Dependencies thêm (Cargo.toml)

Runtime: `sha2`, `hex`, `ed25519-dalek`, `ureq` (`default-features = false` + feature `tls`), `getrandom`, `png`. Build-dep: `winresource`. Phiên bản lấy theo Dioxus (`sha2 0.10`, `hex 0.4`, `ed25519-dalek 2`, `ureq 2`, `getrandom 0.2`, `png 0.17`, `winresource 0.1`) — tất cả đã có sẵn trong cargo registry local nên build offline được. **Không** thêm `rfd` (dùng `prompt_for_paths`), **không** thêm tokio, **không** thêm reqwest.

`release_tool` (CLI ký manifest): **giữ đúng mô hình Dioxus** — một module `services/release_tool.rs` có `maybe_run()` được gọi đầu `main()` (`cargo run -- update-tool keygen|sign-manifest|sign-asset`), không thêm `[[bin]]` riêng. Đã xác minh Dioxus làm vậy (`main.rs:10 mod release_tool; main.rs:34-36`), và `scripts/update-tool.ps1` của Dioxus chỉ là wrapper đặt `CARGO_TARGET_DIR` rồi gọi `cargo run -- update-tool @args` ⇒ port cùng kiểu (target dir riêng của GPUI, vẫn dưới `<project>/target`).

## 14. Tests thêm

- `i18n`: đủ key 2 ngôn ngữ, fallback key-when-missing, không key rỗng.
- `settings`: round-trip + field mới mặc định + clamp + JSON cũ (thiếu field) vẫn load; `language`/`provider` serde names đúng.
- `download`: `validate_https_url`, `sanitize_file_name` (reserved names), `normalize_sha256`, `file_name_from_url`, enqueue/dedupe, state persist reconcile. Test HTTP thật (Dioxus có 1 test với `proof.ovh.net`) → giữ **một** test network dạng `#[ignore]` để không làm `cargo test` mạng-bắt-buộc.
- `update`: SemVer ordering, canonical manifest bytes, signature verify (key tự sinh trong test), rollout gating, `select_asset`, `plan_install` cho windows/linux/macos.
- `tasks`: concurrency cap, cancel, snapshot.
- Scratch dir: dùng `services::scratch_dir(name)` (`<project>/target/test-tmp`) như quy ước hiện tại, không dùng system temp.

## 15. Docs & README phải sửa

- `README.md`: bỏ 3 claim "Downloads and batch jobs are simulated", "Updates are simulated", "Windows keeps the native titlebar"; thêm mục i18n, notifications, terms/security, icon/installer, update tool.
- `docs/DOWNLOAD_AND_UPDATE.md`: ký hiệu `enqueue(url, total_bytes)` → `enqueue(url, expected_sha256, destination_dir)` (lệch đã phát hiện); mô tả manifest + chữ ký + installer.
- `docs/WINDOW_MANAGEMENT.md`: `Bounds::centered(...)` thay vì `WindowBounds::Windowed`; titlebar Windows là custom; Windows ControlArea mapping; vẫn ghi rõ "verified on Windows only", maximize glyph Linux không track state.
- `docs/STORAGE_AND_CLEANUP.md`: kiểm tra lại mapping `logs`/`temp` + thêm `downloads` (không bị cleanup).
- `docs/DESIGN_SYSTEM.md`: bổ sung 13px (`heading`) và 18px (header title) vào scale (lệch đã phát hiện).
- `docs/COMPONENT_CONTRACTS.md`, `docs/TESTING.md` (số test mới), `docs/BUILD_VERIFICATION.md` (bước verify mới: package.ps1, update-tool, icon), `docs/ARCHITECTURE.md` (module mới), `docs/PLATFORM_SUPPORT.md`, `docs/UPGRADE_POLICY.md`.
- Thêm `docs/I18N.md`, `docs/LEGAL_DIALOGS.md`? → **không**: gộp vào `README.md` + `docs/COMPONENT_CONTRACTS.md` để tránh doc sprawl.

## 16. Thứ tự thực hiện (mỗi bước phải xanh trước khi sang bước sau)

1. `Cargo.toml` deps + `build.rs` + `assets/icons/` + `scripts/build-icons.ps1` → `cargo check` xanh, exe có icon.
2. `services/storage.rs`: thêm `downloads` (+ `downloads_state_file`, `ensure_downloads`); test cũ vẫn xanh.
3. `services/settings.rs`: `Language`, `UpdateProvider`, `Channel::Preview`, field update mới + test tương thích JSON cũ.
4. `src/i18n.rs` + test key parity.
5. Port `services/{trusted_key,tasks,download,update}.rs`; xoá `{downloads,updates,batch}.rs`; test port + xanh (`check`, `clippy -D warnings`, `test`).
6. `components/titlebar.rs` viết lại + `main.rs` (`appears_transparent: true`, decorations) + smoke test chạy native.
7. Notifications slideover + account popover + Terms/Security dialogs.
8. Wiring `app.rs`: mọi chuỗi qua `i18n::t`, Language control trong Settings, drains `try_recv` trong `on_tick`, màn Downloads/Updates/Components dùng services thật.
9. `keys/update-signing.{key,pub}`, `scripts/update-tool.ps1`, `installer/windows.iss`, `scripts/package.ps1` → chạy package thật, ra `dist/`.
10. Docs/README + verify cuối: `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo build`, `cargo build --release`, `pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\package.ps1`, launch native (`Responding=True`), `target/test-tmp` sạch.

## 17. Rủi ro đã biết / điều không làm

- Chỉ verify runtime trên Windows; macOS/Linux compile-pass nhưng không test runtime (như template hiện tại).
- GPUI 0.3.0 không có focus-trap cho modal → dialog/slideover mới kế thừa giới hạn accessibility đã ghi trong README.
- `WindowControlArea::Min/Max` của GPUI rơi về `HTCAPTION` nếu cửa sổ không resizable/minimizable → giữ `WindowOptions` resizable (như hiện tại).
- Download/update thật cần mạng; test network để `#[ignore]`. Installer thật chỉ chạy khi có package thật.
- Không làm: auto-relaunch sau install, titlebar context menu, real system telemetry cho Resources (vẫn demo, ghi rõ).
