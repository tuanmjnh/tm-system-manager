# TM Rust Native Build System

> **Tài liệu giao việc cho AI Coding Agent**  
> **Mục tiêu:** Chuẩn hóa quy trình phát triển, build, clean, tạo assets/icons, package, update toolchain và phát hành cho các ứng dụng desktop Rust (ưu tiên Windows, tương thích mở rộng Linux/macOS khi dự án hỗ trợ).  
> **Kiến trúc đề xuất:** `Cargo + Rust xtask + thin .cmd wrappers + native packaging + optional code signing`  
> **Nguyên tắc:** Rust-first, không phụ thuộc PowerShell Execution Policy, không tự thay đổi cấu hình hệ thống, không phá vỡ workflow hiện tại.

---

## 0. Chỉ thị bắt buộc cho AI thực hiện

AI phải đọc toàn bộ tài liệu này trước khi sửa code. Đây là yêu cầu triển khai trên **project đang tồn tại**, không phải tạo một project demo mới.

### 0.1. Không được làm

- Không chạy `Set-ExecutionPolicy`, không thay đổi Execution Policy ở `Process`, `CurrentUser`, `LocalMachine` hoặc bất kỳ scope nào.
- Không yêu cầu người dùng chạy PowerShell với `-ExecutionPolicy Bypass`.
- Không dùng PowerShell làm workflow thực thi chính sau khi hoàn thành migration.
- Không xóa hoặc viết đè các file script cũ trước khi đã đọc và ghi nhận đầy đủ chức năng của chúng.
- Không tự ý thay đổi cấu trúc workspace, package names, feature flags, target triples, app identifier, signing identity hoặc pipeline đang hoạt động.
- Không tự tải binary/tool từ Internet trong lúc build nếu chưa có cơ chế pin version, kiểm tra nguồn và checksum.
- Không ghi certificate, private key, token, password hoặc secret vào Git, log, artifact công khai hay file cấu hình mẫu có giá trị thật.
- Không `clean` các đường dẫn tùy ý, thư mục bên ngoài project hoặc dữ liệu người dùng.
- Không tuyên bố SmartScreen sẽ hết cảnh báo hoàn toàn chỉ nhờ có chữ ký số.

### 0.2. Quy trình bắt buộc

1. Kiểm tra `git status` và ghi nhận thay đổi có sẵn. Không ghi đè thay đổi chưa commit của người dùng.
2. Đọc `Cargo.toml`, `Cargo.lock`, workspace hiện tại, `build.rs`, `.cargo/`, `rust-toolchain.toml` nếu có.
3. Đọc toàn bộ 7 file `.cmd` và 7 file `.ps1` hiện tại:
   - `dev`
   - `build`
   - `clean`
   - `tailwind`
   - `package`
   - `build-icons`
   - `update-tool`
4. Kiểm tra `package.json`, lockfile Node, Tailwind config, icon source, resource files, installer scripts, GitHub Actions và README nếu có.
5. Tạo bảng mapping hành vi cũ → command Rust mới. Không đoán ý nghĩa của `update-tool`; phải đọc script hiện hữu để xác định nó đang cập nhật công cụ nào.
6. Triển khai `xtask` trước, kiểm thử từng lệnh, sau đó mới chuyển `.cmd` sang gọi `cargo xtask`.
7. Chỉ chuyển hoặc xóa PowerShell scripts sau khi chức năng tương đương đã được xác nhận. Có thể giữ bản legacy trong giai đoạn chuyển đổi.
8. Cập nhật README, thêm hướng dẫn setup/doctor/build/package/troubleshooting.
9. Chạy toàn bộ kiểm tra phù hợp với project và báo cáo chính xác lệnh nào pass, fail hoặc chưa thể chạy.

### 0.3. Nguyên tắc tương thích

- Giữ nguyên hành vi mà developer đang dùng nếu không có lý do kỹ thuật rõ ràng để thay đổi.
- Không đổi tên lệnh người dùng quen thuộc nếu không cần thiết.
- Nếu một lệnh cần công cụ ngoài Rust (ví dụ Tailwind CLI hoặc installer compiler), `xtask` phải gọi công cụ đó có kiểm soát, pin version và báo lỗi rõ ràng. “Rust-first” không có nghĩa là phải viết lại mọi compiler/packager bằng Rust.
- Nếu project là GPUI thuần và không có Tailwind, không thêm Node/Tailwind chỉ để làm theo template. Hãy bỏ qua hoặc đánh dấu tính năng Tailwind là không bật.

---

## 1. Mục tiêu và kết quả mong đợi

Sau khi hoàn thành, developer có thể thao tác bằng các lệnh thống nhất:

```powershell
cargo xtask doctor
cargo xtask dev
cargo xtask build
cargo xtask clean
cargo xtask tailwind
cargo xtask icons
cargo xtask package
cargo xtask update-tool
cargo xtask ci
```

Các wrapper Windows vẫn có thể được dùng như sau:

```powershell
.\scripts\dev.cmd
.\scripts\build.cmd
.\scripts\clean.cmd
.\scripts\tailwind.cmd
.\scripts\package.cmd
.\scripts\build-icons.cmd
.\scripts\update-tool.cmd
```

Không cần gõ `Bypass`, không cần chạy PowerShell script trực tiếp, không cần thay đổi Execution Policy của Windows.

### 1.1. Phân biệt môi trường

| Môi trường | Yêu cầu |
|---|---|
| Developer machine | Có Rust toolchain phù hợp; chỉ cài Node/Tailwind hoặc installer tool nếu project thật sự cần |
| CI build machine | Cài toolchain và các dependency đúng target; dùng lockfile và version đã pin |
| End user / Production | Chỉ nhận binary hoặc installer đã đóng gói; không cần Rust, Cargo, Node hay source scripts |

**Lưu ý:** `cargo xtask` vẫn cần Cargo/Rust trên máy developer. Người dùng cuối không chạy `cargo xtask`; họ nhận artifact đã build.

### 1.2. Tiêu chí thành công tổng quát

- Không có workflow chính nào gọi `powershell.exe -ExecutionPolicy Bypass`.
- Không có bước nào thay đổi Execution Policy hoặc yêu cầu quyền Administrator để build thông thường.
- Một developer có thể chạy các lệnh chuẩn từ thư mục gốc project.
- 7 file `.cmd` (nếu tiếp tục giữ) chỉ là wrapper gọi Cargo/Rust, không tự chứa logic build.
- Các lệnh có exit code đúng; lỗi từ Cargo/tool con được truyền lại.
- `clean` chỉ xóa thư mục build được cho phép.
- Build/package có output ổn định, không rải file sản phẩm vào source root.
- Không có signing secret trong repository hoặc log.
- README phản ánh đúng hành vi thực tế.

---

## 2. Kiến trúc mục tiêu

```text
project/
├── .cargo/
│   └── config.toml
├── .github/
│   └── workflows/
│       ├── ci.yml
│       └── release.yml                 # nếu project phát hành qua GitHub
├── assets/
│   ├── icons/                          # nếu project có icon pipeline
│   └── ...
├── scripts/
│   ├── dev.cmd
│   ├── build.cmd
│   ├── clean.cmd
│   ├── tailwind.cmd
│   ├── package.cmd
│   ├── build-icons.cmd
│   ├── update-tool.cmd
│   └── legacy/                         # chỉ trong giai đoạn chuyển đổi nếu cần
├── src/
├── xtask/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── cli.rs
│       ├── commands/
│       │   ├── mod.rs
│       │   ├── dev.rs
│       │   ├── build.rs
│       │   ├── clean.rs
│       │   ├── tailwind.rs
│       │   ├── icons.rs
│       │   ├── package.rs
│       │   ├── update_tool.rs
│       │   ├── doctor.rs
│       │   └── ci.rs
│       ├── config.rs
│       ├── process.rs
│       ├── paths.rs
│       └── errors.rs
├── target/                              # Cargo build output; không commit
├── dist/                                # artifacts; không commit
├── Cargo.toml
├── Cargo.lock
├── README.md
└── BUILDING.md                          # hướng dẫn build chi tiết
```

Đây là cấu trúc tham chiếu, không phải yêu cầu tạo đủ mọi file một cách máy móc. AI phải thích ứng với cấu trúc thực tế, giữ các crate đang có và chỉ thêm những thành phần cần thiết.

### 2.1. Thành phần và trách nhiệm

| Thành phần | Trách nhiệm |
|---|---|
| Cargo | Compile, test, check, clippy, fmt, quản lý dependency Rust |
| `xtask` | Điều phối workflow của project, kiểm tra prerequisites, xử lý path, gọi tool con, đóng gói và báo cáo |
| `.cargo/config.toml` | Định nghĩa alias `cargo xtask` |
| `.cmd` | Wrapper tùy chọn để gọi command tương ứng trên Windows |
| Tool ngoài (nếu có) | Thực hiện đúng nhiệm vụ chuyên biệt như Tailwind CLI hoặc installer compiler |
| GitHub Actions | CI, build matrix, tạo release artifacts và ký số khi đã cấu hình |
| Installer/updater runtime | Cài đặt và cập nhật app cho end user; không đồng nhất với `xtask update-tool` |

### 2.2. Không đưa build logic vào app runtime

- `xtask` là developer/build tooling, không phải thành phần bắt buộc của executable phát hành.
- Không thêm dependency build tooling vào crate UI/runtime nếu chỉ `xtask` cần dùng.
- Không để ứng dụng desktop phải gọi Cargo hoặc PowerShell khi khởi động.

---

## 3. Tích hợp Cargo workspace và alias

### 3.1. Alias

Thêm vào `.cargo/config.toml`:

```toml
[alias]
xtask = "run --package xtask --"
```

Không ghi đè alias có sẵn. Nếu `.cargo/config.toml` đã có `[alias]`, hãy merge key `xtask` vào bảng hiện tại.

Cargo hỗ trợ alias trong cấu hình project; config được tìm từ thư mục hiện tại và các thư mục cha. Vì vậy wrapper nên đổi working directory về project root trước khi gọi Cargo.

Tài liệu: [Cargo Configuration – Aliases](https://doc.rust-lang.org/cargo/reference/config.html#alias).

### 3.2. Workspace

Nếu project chưa có workspace, có thể bổ sung vào `Cargo.toml` gốc:

```toml
[workspace]
members = ["xtask"]
resolver = "2"
```

Nếu root `Cargo.toml` đã là workspace:

- Thêm `xtask` vào `members` hiện tại hoặc pattern phù hợp.
- Không tạo `[workspace]` thứ hai.
- Không xóa `default-members`, `exclude`, `workspace.dependencies`, `workspace.package`, `[profile]` hoặc `[patch]` đang tồn tại.
- Giữ crate app hiện tại là package/member đúng như trước.

Nếu project có workspace lồng nhau hoặc xtask không thể được thêm an toàn, hãy đề xuất phương án tương thích riêng thay vì sửa cấu trúc lớn.

Tài liệu: [Cargo Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html).

### 3.3. Package `xtask`

Mẫu manifest tối thiểu:

```toml
[package]
name = "xtask"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
```

Yêu cầu:

- Tuân theo Rust edition và MSRV hiện tại của project. Không tự ý hạ hoặc nâng edition.
- Nếu workspace đã quản lý dependency tập trung, sử dụng `workspace.dependencies`.
- Chỉ dùng dependency thật sự cần thiết. Có thể dùng `std` nếu CLI rất nhỏ; không thêm framework lớn.
- `Cargo.lock` phải được cập nhật và commit nếu repository hiện đang commit lockfile.

---

## 4. Thiết kế CLI chuẩn

### 4.1. Danh sách command

| Command | Mục đích | Ghi chú |
|---|---|---|
| `cargo xtask dev` | Chạy app ở chế độ development | Giữ behavior hiện tại của `dev.ps1` |
| `cargo xtask build` | Build app | Hỗ trợ debug/release và target nếu cần |
| `cargo xtask clean` | Xóa build output được phép | Có guard path và chế độ xác nhận nếu cần |
| `cargo xtask tailwind` | Build/watch Tailwind nếu project có dùng | Không bắt buộc với GPUI thuần |
| `cargo xtask icons` | Tạo/copy/convert icon và resource | Giữ source asset hiện tại |
| `cargo xtask package` | Tạo portable archive/installer/package | Không tự chọn installer technology khi chưa audit |
| `cargo xtask update-tool` | Cập nhật tool theo đúng nghĩa script cũ | Không tự đổi thành app auto-updater |
| `cargo xtask doctor` | Kiểm tra toolchain và prerequisites | Hỗ trợ text output; JSON là tùy chọn |
| `cargo xtask ci` | Chạy chuỗi kiểm tra CI tiêu chuẩn | Không chứa signing secret |
| `cargo xtask help` | Hiển thị trợ giúp | Có ví dụ |

### 4.2. Tham số đề xuất

Các tham số chỉ triển khai nếu phù hợp với workflow hiện tại:

```text
cargo xtask dev [--release] [--features <features>] [-- <app-args...>]
cargo xtask build [--release] [--target <triple>] [--features <features>]
cargo xtask clean [--all] [--dry-run]
cargo xtask tailwind [--watch]
cargo xtask icons [--check]
cargo xtask package [--format portable|installer|msix] [--target <triple>]
cargo xtask update-tool [--check-only]
cargo xtask doctor [--json]
cargo xtask ci [--release]
```

Không tạo tham số giả nếu implementation chưa hỗ trợ. `--help` phải liệt kê chính xác các tham số thật sự được hỗ trợ.

### 4.3. Cách gọi process an toàn

- Dùng `std::process::Command` với executable và từng argument riêng biệt.
- Không nối toàn bộ command thành một chuỗi shell để thực thi.
- Chỉ gọi `cmd.exe /C` khi bắt buộc phải chạy một executable dạng `.cmd` của tool bên ngoài trên Windows; phải xử lý quoting rõ ràng.
- Không gọi `powershell.exe` cho các tác vụ chuẩn.
- Không tải hoặc cài tool âm thầm.
- In command ở chế độ verbose, nhưng phải che/redact secret và token.
- Kế thừa stdout/stderr để developer thấy log trực tiếp.
- Truyền exit code của process con về process `xtask`.
- Nếu executable không tồn tại, hiển thị tên tool, phiên bản yêu cầu và hướng dẫn cài đặt.

### 4.4. Working directory

`xtask` phải xác định project root dựa trên vị trí manifest của chính nó, không phụ thuộc developer đang đứng ở thư mục nào.

- Ưu tiên `env!("CARGO_MANIFEST_DIR")` trong crate `xtask`, sau đó xác định workspace root một cách rõ ràng.
- Chuẩn hóa đường dẫn bằng `Path`/`PathBuf`.
- Hỗ trợ đường dẫn có dấu cách và Unicode.
- Không phụ thuộc vào current directory tình cờ của terminal.

---

## 5. Windows `.cmd` wrappers

### 5.1. Mục tiêu

Giữ trải nghiệm chạy nhanh bằng `.cmd`, nhưng các file này không chứa business/build logic. Chúng chỉ điều hướng về project root, gọi `cargo xtask <command>`, rồi trả lại exit code.

### 5.2. Mẫu wrapper

Ví dụ `scripts/dev.cmd`:

```bat
@echo off
setlocal
pushd "%~dp0.." || exit /b 1
cargo xtask dev %*
set "EXIT_CODE=%ERRORLEVEL%"
popd
exit /b %EXIT_CODE%
```

Các wrapper còn lại dùng cùng mẫu, chỉ thay command:

| File | Command được gọi |
|---|---|
| `dev.cmd` | `cargo xtask dev` |
| `build.cmd` | `cargo xtask build` |
| `clean.cmd` | `cargo xtask clean` |
| `tailwind.cmd` | `cargo xtask tailwind` |
| `package.cmd` | `cargo xtask package` |
| `build-icons.cmd` | `cargo xtask icons` |
| `update-tool.cmd` | `cargo xtask update-tool` |

### 5.3. Yêu cầu wrapper

- Không chứa `powershell.exe`, `-NoProfile`, `-ExecutionPolicy`, `Bypass` hoặc `Set-ExecutionPolicy`.
- Không yêu cầu quyền Administrator.
- Không hardcode đường dẫn máy cá nhân như `D:\...`, `C:\Users\...`.
- Giữ `%*` để chuyển tiếp tham số tùy chọn.
- Phải trả exit code của Cargo/xtask.
- Có thể bổ sung thông báo thân thiện khi `cargo` chưa nằm trong `PATH`.
- Không dùng `start` để mở process detached nếu command cần trả trạng thái hoàn tất.

### 5.4. Khi nào có thể bỏ `.cmd`?

Chỉ bỏ wrappers nếu người dùng xác nhận không cần workflow Windows này. Không cần bỏ chúng để đạt mục tiêu Rust-first. `.cmd` không gây ra vấn đề Execution Policy; vấn đề cũ đến từ việc wrapper khởi chạy PowerShell script có yêu cầu policy.

---

## 6. Đặc tả chi tiết từng command

### 6.1. `dev`

Mục tiêu:

- Chạy ứng dụng desktop ở chế độ phát triển.
- Giữ đúng package/bin/features và arguments hiện có.
- Cho phép truyền app arguments sau `--` nếu project có nhu cầu.

Yêu cầu:

- Mặc định dùng profile dev và không package installer.
- Giữ stdout/stderr trực tiếp.
- Báo rõ package/bin được chạy nếu workspace có nhiều binary.
- Không tự động xóa build cache.
- Không tự cập nhật toolchain hoặc dependency khi developer chạy dev.

### 6.2. `build`

Mục tiêu:

- Build app thông qua Cargo.
- Hỗ trợ tối thiểu debug và release.
- Hỗ trợ `--target` nếu project có cross-compilation.

Yêu cầu:

- Dùng `cargo build` và arguments có cấu trúc.
- Release/CI nên dùng `--locked` khi lockfile được quản lý trong repo.
- Không tự bật feature không có trong project.
- Không copy file build vào source root.
- In chính xác đường dẫn binary đầu ra sau khi build thành công.

### 6.3. `clean`

Mục tiêu:

- Dọn build artifacts có thể tái tạo, mặc định là Cargo `target/` hoặc các thư mục được project khai báo.

Yêu cầu an toàn:

1. Chỉ cho phép xóa allowlist như `target/`, thư mục intermediate do xtask tạo và cache được cấu hình.
2. Chuẩn hóa/canonicalize đường dẫn trước khi xóa.
3. Kiểm tra đường dẫn đích nằm bên trong project root hoặc một build directory đã khai báo rõ ràng.
4. Không theo symlink để xóa dữ liệu bên ngoài project.
5. Không xóa `assets/`, `src/`, `data/`, `.env`, file database, file người dùng hoặc cấu hình cá nhân.
6. Không mặc định xóa `dist/` nếu trong đó có release artifacts cần giữ.
7. `--dry-run` (nếu có) phải liệt kê đúng thứ sẽ bị xóa mà không thực thi.
8. Các hành động xóa mở rộng cần xác nhận hoặc cờ explicit phù hợp.

### 6.4. `tailwind`

Trước khi triển khai phải kiểm tra project:

- Có `tailwind.config.*`, CSS input, package manifest hoặc Tailwind CLI hiện hữu không?
- Tailwind version là gì?
- CLI có được pin trong lockfile/package manager không?
- Output CSS được app sử dụng ở đâu?

Quy tắc:

- Nếu project GPUI thuần không dùng Tailwind, không cài Node/Tailwind. Command có thể báo “Tailwind chưa được cấu hình cho project này” và kết thúc theo policy đã thống nhất.
- Nếu có Tailwind, gọi đúng CLI local đã pin; không dùng `npx` theo cách có thể tự tải phiên bản bất kỳ.
- Hỗ trợ build one-shot và watch nếu script cũ có.
- Không thay đổi version Tailwind hoặc cấu trúc CSS trong cùng task migration trừ khi cần thiết và đã có bằng chứng.
- Trên Windows, nếu tool được cung cấp dưới dạng `.cmd`, xử lý việc gọi nó có kiểm soát; ưu tiên executable Node/binary local có version cố định khi có thể.
- Không gọi PowerShell chỉ để chạy Tailwind.

### 6.5. `icons`

Trước khi triển khai phải xác định icon pipeline hiện tại:

- Nguồn SVG/PNG/ICO/ICNS nằm ở đâu?
- Có generate nhiều kích cỡ không?
- Có icon dùng cho UI và icon nhúng vào executable/installer không?
- Có `build.rs`, `winresource`, `embed-resource` hoặc công cụ riêng không?

Yêu cầu:

- Giữ source icon làm nguồn sự thật duy nhất.
- Generate/copy output vào thư mục build/generated đã xác định; không ghi đè source.
- Chỉ thêm tool chuyển đổi thật sự cần.
- Không tự tải icon hay lấy hình ảnh bên ngoài.
- Có chế độ `--check` nếu hữu ích để kiểm tra assets đã được generate đồng bộ.
- Với Windows executable resource, sử dụng cơ chế tương thích với toolchain hiện tại; không tự thay build system nếu chưa audit `build.rs`.

### 6.6. `package`

Mục tiêu:

- Tạo artifact phân phối từ binary release và các resource cần thiết.
- Đầu ra ở thư mục `dist/` hoặc cấu trúc đã có của project.
- Không ghi artifact vào source root.

Trước khi chọn công nghệ package, AI phải xác định:

- App target chỉ Windows hay có Linux/macOS?
- Cần portable ZIP, installer, MSIX hay nhiều định dạng?
- Có cần tạo shortcut, uninstall entry, file association, protocol handler hoặc auto-start không?
- Có runtime/DLL/data assets cần đi kèm không?
- Có cần per-user install không? Mặc định ưu tiên cài cho user hiện tại, không yêu cầu Administrator nếu app không cần đặc quyền hệ thống.

Yêu cầu:

- Không ép buộc một installer framework cụ thể nếu project chưa có yêu cầu.
- Có thể tạo portable archive trước để giảm dependency.
- Installer format là adapter độc lập, cấu hình theo project.
- Tách build binary, assemble staging directory, sign, package và checksum thành các bước riêng.
- Đảm bảo version, app name, publisher metadata và architecture nhất quán.
- Không đưa `.env`, token, source secrets, debug logs hoặc file cá nhân vào package.
- Xác minh package có đủ executable và runtime assets.
- Sinh checksum SHA-256 cho artifact release nếu pipeline hỗ trợ.

Cấu trúc output tham khảo:

```text
dist/
└── <version>/
    └── <target-triple>/
        ├── portable/
        │   ├── <app-name>.exe
        │   └── assets/                 # nếu cần
        ├── installer/                  # nếu được cấu hình
        └── checksums.txt
```

Không bắt buộc giữ nguyên cấu trúc mẫu nếu project hiện có conventions khác.

### 6.7. `update-tool`

**Đây là command cần audit kỹ nhất. Không được suy đoán.**

AI phải đọc `scripts/update-tool.ps1` hiện tại và xác định chính xác nó cập nhật gì, ví dụ:

- Rust toolchain/components/targets;
- Tailwind CLI hoặc Node tools;
- công cụ generate icon;
- package/installer tool;
- một utility do project quản lý;
- hay logic khác.

Sau đó:

- Giữ nguyên ý nghĩa command hoặc đề xuất tên mới nhưng vẫn giữ alias tương thích.
- Ưu tiên version pin/config rõ ràng.
- Có `--check-only` nếu phù hợp.
- Không nâng dependency của app ngoài ý muốn.
- Không tự chạy update trong `dev` hoặc `build`.
- Có log nêu phiên bản trước/sau và tool nào được thay đổi.
- Không dùng quyền Administrator trừ khi công cụ cụ thể thực sự yêu cầu; nếu yêu cầu phải báo trước.
- Không tự tải binary không xác thực nguồn/checksum.

**Phân biệt:** `xtask update-tool` là tác vụ cập nhật developer tools theo script cũ. Nó không phải cơ chế tự cập nhật ứng dụng đã cài trên máy end user. Runtime app updater phải là module riêng, có xác minh chữ ký/hash và quy trình rollback an toàn.

### 6.8. `doctor`

Nên triển khai như một command chuẩn để giảm lỗi môi trường.

Kiểm tra tối thiểu:

- `rustc --version`, `cargo --version`;
- toolchain/target cần thiết;
- workspace/manifest có đọc được không;
- các external tools chỉ khi feature tương ứng được bật;
- icon/Tailwind config có hợp lệ không;
- output directories và quyền ghi;
- Git status có thể hiển thị cảnh báo nhưng không bắt buộc Git để chạy app build;
- signing configuration có đủ hay chưa nếu người dùng yêu cầu signed release.

Ví dụ output:

```text
[OK] Rust toolchain
[OK] Cargo workspace
[OK] Windows target
[SKIP] Tailwind (not configured)
[OK] Icon inputs
[WARN] Code signing is not configured; release will be unsigned
```

`doctor` không được tự cài đặt hoặc tự sửa hệ thống. Nó chỉ kiểm tra và hướng dẫn.

### 6.9. `ci`

Chuỗi CI tham chiếu:

1. `cargo fmt --all -- --check`
2. `cargo check --workspace --all-targets --locked` nếu workspace/lockfile phù hợp
3. `cargo clippy --workspace --all-targets -- -D warnings` nếu policy project cho phép
4. `cargo test --workspace --locked`
5. `cargo build --release --locked`
6. Kiểm tra generated assets/package nếu project có.

Điều chỉnh theo workspace thật. Không bắt buộc `--workspace` nếu project có member không thể build trên host. Không thêm `-D warnings` nếu codebase hiện chưa đạt và task không có scope xử lý warnings; thay vào đó báo tình trạng và giữ baseline hiện có.

---

## 7. Cấu hình build và path

Nếu project cần cấu hình tùy biến, cân nhắc một file `xtask.toml` ở root. Không tạo config phức tạp nếu constants hiện tại đủ dùng.

Ví dụ schema tham khảo (các giá trị chỉ minh họa):

```toml
[project]
name = "my-desktop-app"

[build]
package = "my-desktop-app"
binary = "my-desktop-app"
default_profile = "dev"

[paths]
dist = "dist"
generated = "target/generated"

[features]
tailwind = false
icons = true

[tailwind]
# Chỉ dùng khi tailwind.enabled = true
cli = "node_modules/.bin/tailwindcss"
input = "assets/styles/input.css"
output = "assets/generated/app.css"

[package]
portable = true
installer = false
msix = false
```

Nếu dùng file cấu hình:

- Có schema validation và thông báo lỗi rõ.
- Relative paths được resolve từ project root, không phải terminal current directory.
- Không đặt secret trong file này.
- Đưa cấu hình mẫu có comment vào repo.
- Chỉ thêm `serde`/`toml` dependency khi thật sự cần.

---

## 8. Toolchain và tính tái lập

- Tôn trọng `rust-toolchain.toml` hiện hữu.
- Nếu project chưa pin toolchain, đề xuất pin stable hoặc version phù hợp sau khi kiểm tra dependency/MSRV; không tự cập nhật Rust version trong migration không liên quan.
- Commit `Cargo.lock` cho desktop application nếu repository đang sử dụng lockfile.
- Release build dùng `--locked` để tránh tự thay đổi dependency graph.
- Pin Node/Tailwind/installer tools bằng lockfile hoặc version rõ ràng nếu được dùng.
- Không dùng `latest` làm version cố định cho release build.
- Ghi lại prerequisite chính xác trong `BUILDING.md`.

---

## 9. Đóng gói và Windows runtime

### 9.1. Binary và runtime dependencies

Rust binary thường không cần cài Rust trên máy end user, nhưng vẫn phải kiểm tra dependency native/runtime thực tế của app.

AI cần:

- Kiểm tra import/native DLL/runtime dependencies của app.
- Kiểm tra asset/config files được load bằng relative path có tồn tại trong package.
- Tránh dựa vào current working directory là project root khi app khởi động.
- Không copy toàn bộ `target/` vào package.
- Không bundle development toolchain vào installer.
- Xác định architecture (x64/ARM64) của từng artifact.

Không tự bundle WebView2 hoặc runtime khác nếu app không sử dụng nó. Chỉ đóng gói dependency có bằng chứng từ dependency graph/runtime inspection.

### 9.2. Portable và installer

Khuyến nghị theo thứ tự:

1. Tạo portable package có thể kiểm chứng.
2. Sau đó bổ sung installer format phù hợp với yêu cầu phân phối.
3. Thử cài, chạy, upgrade và uninstall trên môi trường Windows sạch hoặc VM/test machine.

Installer không nên yêu cầu Administrator mặc định nếu app chỉ cài trong profile người dùng và không cần thay đổi hệ thống.

### 9.3. Không nhầm build artifact với staging runtime

- `target/` là Cargo build cache/output.
- `dist/` là artifact phân phối.
- Nếu project có thư mục `staging/` để chạy production test song song với dev, giữ chức năng đó độc lập và không dùng `clean` thông thường để xóa staging data.
- Không trộn thư mục staging dữ liệu/runtime với thư mục đóng gói release.

---

## 10. Code signing và SmartScreen

Đây là một pipeline tùy chọn theo môi trường phát hành, không phải điều kiện để chạy `cargo build` hoặc build local.

### 10.1. Ba trạng thái rõ ràng

| Trạng thái | Hành vi |
|---|---|
| `unsigned` | Build/package không ký; thông báo rõ artifact chưa ký |
| `signed` | Ký bằng certificate/dịch vụ hợp lệ và xác minh chữ ký |
| `signing-required` | Release job fail nếu thiếu signing identity/config |

Không tự sinh self-signed certificate và quảng cáo nó là chứng chỉ nhà phát hành đáng tin cậy.

### 10.2. Quy tắc bảo mật

- Private key/certificate secret không được commit.
- CI secrets chỉ được đưa vào job phát hành cần thiết; giới hạn repository/environment permissions.
- Không `echo` hoặc in secret ra log.
- Không đưa password/PFX path chứa secret vào command log dạng plain text.
- Ký artifact cuối cùng và xác minh chữ ký sau khi ký.
- Không chỉnh sửa binary/package đã ký.
- Tạo checksum sau khi artifact cuối đã hoàn thành.
- Dùng timestamping theo quy trình của nhà cung cấp khi công cụ/chứng chỉ hỗ trợ.

Windows SDK SignTool có thể ký và xác minh file hỗ trợ. Chỉ gọi SignTool khi đã cấu hình signing toolchain; không bắt buộc cài Windows SDK cho build local không ký.

Tài liệu: [Microsoft SignTool](https://learn.microsoft.com/en-us/windows/desktop/seccrypto/signtool).

### 10.3. SmartScreen không có cách bảo đảm bỏ cảnh báo tức thì

- Chữ ký số xác minh nhà phát hành và tính toàn vẹn; nó không bảo đảm một file mới sẽ không bị SmartScreen cảnh báo.
- Reputation có thể tích lũy theo publisher identity và file/download reputation.
- Dùng cùng publisher identity nhất quán qua các release giúp duy trì publisher reputation.
- Unsigned binaries có thể phải xây dựng file reputation lại cho từng binary/version.
- Self-signed certificate không phù hợp để phân phối công khai cho người dùng không quản lý.
- Microsoft Store là con đường có trải nghiệm SmartScreen thuận lợi nhất theo tài liệu Microsoft; app Store được Store ký lại.
- Không quảng cáo EV certificate như một cách bỏ qua SmartScreen tức thì; Microsoft đã thay đổi hành vi này.

Tài liệu:
- [SmartScreen reputation for Windows app developers](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
- [Code signing options for Windows app developers](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- [Choose a distribution path for your Windows app](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/choose-distribution-path)

**Lưu ý về khả năng sử dụng dịch vụ:** điều kiện khu vực và loại tài khoản của Microsoft Artifact Signing có thể giới hạn khả năng đăng ký. AI không được mặc định rằng mọi cá nhân/quốc gia đều đủ điều kiện; phải kiểm tra điều khoản hiện hành trước khi đưa vào hướng dẫn mua/dùng. Nếu không phù hợp, ghi nhận phương án OV code-signing certificate từ CA đáng tin cậy hoặc Microsoft Store tùy mô hình phát hành.

---

## 11. GitHub Actions / CI-CD

Nếu project dùng GitHub, tạo hoặc chuẩn hóa hai workflow tách biệt.

### 11.1. `ci.yml`

Trigger tham chiếu:

- `push` lên branch chính.
- `pull_request`.
- `workflow_dispatch` tùy nhu cầu.

Nhiệm vụ:

- Checkout.
- Cài Rust toolchain/targets cần thiết.
- Cache Cargo đúng cách.
- Chạy fmt/check/clippy/test.
- Build thử artifact unsigned nếu cần.
- Không cần signing secret.

### 11.2. `release.yml`

Trigger theo tag/version hoặc manual approval.

Nhiệm vụ:

1. Xác minh tag/version và source commit.
2. Build release theo target matrix đã hỗ trợ.
3. Assemble package.
4. Ký nếu signing được cấu hình và release policy yêu cầu.
5. Verify signature.
6. Sinh SHA-256 checksums.
7. Upload artifact/release.
8. Lưu release metadata và log không chứa secret.

### 11.3. Secrets

- Tên secret phải có ý nghĩa rõ, ví dụ `WINDOWS_SIGNING_*`; không đưa giá trị thật vào tài liệu.
- Chỉ expose secrets trong release job cần ký.
- Sử dụng GitHub Environments/approval nếu phù hợp.
- Hạn chế `permissions` ở mức tối thiểu.
- Không chạy signing job từ pull request không đáng tin cậy.

Tài liệu: [GitHub Actions Secrets](https://docs.github.com/en/actions/concepts/security/secrets).

---

## 12. App auto-update: phạm vi riêng, không gộp vào `update-tool`

Nếu project có yêu cầu tự cập nhật ứng dụng desktop, đó là module runtime/phân phối riêng và cần thiết kế sau khi build/package pipeline ổn định.

Yêu cầu an toàn tối thiểu cho app updater tương lai:

- Chỉ kết nối nguồn HTTPS đã cấu hình.
- Manifest có app id, version, platform, architecture, download URL, file size và SHA-256.
- Xác minh hash trước khi cài.
- Với release công khai, nên xác minh chữ ký hoặc metadata được ký; hash đơn thuần từ cùng một nguồn không thay thế chữ ký nhà phát hành.
- Download vào file tạm, xác minh, sau đó mới chuyển thành bản cập nhật.
- Không ghi đè executable đang chạy trực tiếp nếu nền tảng không hỗ trợ; dùng helper/restart strategy phù hợp.
- Có rollback hoặc khả năng phục hồi khi update lỗi.
- Không tự động cài update có quyền cao hoặc thay đổi hệ thống nếu chưa có consent/authorization cần thiết.
- Có setting chọn auto-check, notify-only hoặc manual update.
- Log version trước/sau và kết quả nhưng không chứa secret.

Không triển khai updater runtime trong task này trừ khi repository đã có module đó và user yêu cầu rõ. Task hiện tại chỉ cần giữ đúng chức năng `update-tool` cũ và chuẩn hóa build scripts.

---

## 13. README và tài liệu developer

Cập nhật README để có phần Quick Start ngắn:

```powershell
cargo xtask doctor
cargo xtask dev
```

Và hướng dẫn tương đương qua `.cmd`:

```powershell
.\scripts\dev.cmd
```

Tạo/cập nhật `BUILDING.md` gồm:

1. Prerequisites theo hệ điều hành.
2. Rust toolchain/version/targets.
3. Cách chạy `doctor`.
4. Bảng lệnh và ví dụ.
5. Tailwind/icons setup chỉ khi project dùng.
6. Build release và package.
7. Vị trí output.
8. Cách cấu hình signing (chỉ mô tả tên biến/secret, không có giá trị thật).
9. Cách xử lý các lỗi phổ biến.
10. Ghi chú rằng không cần thay đổi PowerShell Execution Policy.

README không được hướng dẫn chạy `Set-ExecutionPolicy` như prerequisite nữa.

---

## 14. Kiểm thử bắt buộc

### 14.1. Kiểm thử logic xtask

- `--help` và help từng command.
- Sai command/argument phải báo lỗi dễ hiểu và exit code khác 0.
- Tool ngoài không tồn tại phải báo đúng tên tool cần cài.
- Process con trả lỗi thì xtask phải trả lỗi.
- Kiểm tra path có dấu cách và Unicode.
- Kiểm tra chạy từ project root và từ thư mục khác.
- `clean --dry-run` không xóa file.
- `clean` không thể xóa path ngoài allowlist.
- Không log secret.

### 14.2. Kiểm thử Windows wrappers

Với từng file `.cmd`:

- Chạy được từ PowerShell terminal bằng ` .\scripts\<name>.cmd `.
- Chạy được từ `cmd.exe`.
- Chạy được khi terminal đang ở thư mục khác (wrapper tự chuyển về project root).
- Chuyển tiếp argument đúng.
- Trả exit code chính xác.
- Không yêu cầu Administrator.
- Không gọi PowerShell script.

### 14.3. Kiểm thử build/package

- `cargo check` hoặc tương đương pass.
- Build debug pass.
- Build release pass.
- Binary nằm đúng output path.
- Package chứa đúng runtime resources.
- Không có `.env`, secret hoặc source files ngoài dự kiến trong package.
- Installer install/run/uninstall được nếu đã triển khai installer.
- Kiểm tra file signature chỉ khi signing đã cấu hình.

### 14.4. Kiểm tra tĩnh migration PowerShell

Quét workflow chính và scripts:

- Không còn lệnh gọi `powershell.exe` để chạy các tác vụ dev/build/package.
- Không còn `-ExecutionPolicy Bypass` trong wrappers/workflows.
- Không còn lệnh `Set-ExecutionPolicy` trong build scripts.
- Nếu `.ps1` được giữ trong `scripts/legacy`, phải ghi rõ không còn được workflow mới gọi.

Không cần xóa các file tài liệu lịch sử chỉ vì chúng có nhắc đến PowerShell; chỉ cần workflow thực thi không phụ thuộc vào chúng.

---

## 15. Thứ tự triển khai đề xuất

### Phase 0 — Audit, không sửa hành vi

- [ ] Ghi nhận git status.
- [ ] Đọc 7 `.cmd` và 7 `.ps1`.
- [ ] Lập bảng mapping command cũ → chức năng thật.
- [ ] Audit workspace/build.rs/assets/package/CI.
- [ ] Ghi nhận các prerequisite đang cần.
- [ ] Báo cáo rủi ro và thay đổi tối thiểu đề xuất.

### Phase 1 — Tạo xtask nền tảng

- [ ] Thêm xtask package.
- [ ] Thêm Cargo alias.
- [ ] Tích hợp vào workspace mà không phá package hiện tại.
- [ ] Xây process runner, project-root resolver và error handling.
- [ ] Xây CLI/help.
- [ ] Implement `doctor` trước để xác nhận môi trường.

### Phase 2 — Chuyển các lệnh Cargo cơ bản

- [ ] Implement `dev`.
- [ ] Implement `build`.
- [ ] Implement `clean` với path safety.
- [ ] Test trên Windows.

### Phase 3 — Chuyển external tools

- [ ] Implement `tailwind` nếu project có Tailwind.
- [ ] Implement `icons` theo pipeline asset hiện tại.
- [ ] Implement `update-tool` dựa đúng script hiện hữu.
- [ ] Không tự nâng version ngoài phạm vi.

### Phase 4 — Packaging

- [ ] Audit dependency/runtime files.
- [ ] Xây staging package folder.
- [ ] Build portable artifact.
- [ ] Bổ sung installer format nếu có yêu cầu.
- [ ] Sinh checksum.
- [ ] Kiểm thử cài/chạy/gỡ trên môi trường sạch.

### Phase 5 — Wrapper và tài liệu

- [ ] Chuyển 7 `.cmd` sang gọi Cargo xtask.
- [ ] Giữ tương thích argument/exit code.
- [ ] Di chuyển `.ps1` sang legacy hoặc xóa sau khi xác nhận parity.
- [ ] Cập nhật README và BUILDING.md.

### Phase 6 — CI/CD và signing (tùy chọn)

- [ ] Tạo CI validation.
- [ ] Tạo release build pipeline.
- [ ] Cấu hình signing chỉ khi có certificate/service hợp lệ.
- [ ] Verify signature.
- [ ] Kiểm tra artifact cuối cùng.

---

## 16. Definition of Done

Chỉ đánh dấu hoàn thành khi tất cả điều kiện áp dụng đều đạt:

- [ ] `cargo xtask help` hoạt động.
- [ ] `cargo xtask doctor` báo đúng prerequisites.
- [ ] `cargo xtask dev` chạy đúng app.
- [ ] `cargo xtask build` build thành công.
- [ ] `cargo xtask clean` an toàn và không đụng dữ liệu người dùng.
- [ ] `tailwind` hoạt động nếu project dùng Tailwind; nếu không, được đánh dấu not configured và không cài thêm dependency.
- [ ] `icons` tái tạo đúng các asset/resource cũ.
- [ ] `update-tool` giữ đúng ý nghĩa script cũ.
- [ ] `package` tạo artifact ở đúng thư mục và có thể chạy trên môi trường kiểm thử phù hợp.
- [ ] 7 `.cmd` wrappers gọi xtask, truyền arguments và trả exit code đúng.
- [ ] Không còn yêu cầu `ExecutionPolicy Bypass`.
- [ ] Không có bước tự thay đổi Execution Policy.
- [ ] Không phát sinh yêu cầu Administrator cho workflow build thông thường.
- [ ] CI checks pass hoặc mọi lỗi baseline được ghi rõ, không che giấu.
- [ ] README/BUILDING.md cập nhật chính xác.
- [ ] Không có secrets hoặc certificate private key trong repository.
- [ ] Báo cáo cuối có danh sách file tạo/sửa/xóa và lệnh kiểm thử thực tế.

---

## 17. Mẫu báo cáo AI sau khi thực hiện

AI phải kết thúc bằng báo cáo theo cấu trúc sau:

```text
# Implementation Report

## 1. Audit summary
- Workspace/package structure:
- Existing scripts and their actual responsibilities:
- Existing external tools:

## 2. Changes made
- Added:
- Updated:
- Removed/moved:
- Preserved:

## 3. New commands
- cargo xtask doctor:
- cargo xtask dev:
- cargo xtask build:
- cargo xtask clean:
- cargo xtask tailwind:
- cargo xtask icons:
- cargo xtask package:
- cargo xtask update-tool:

## 4. Windows wrappers
- Tested wrappers:
- Argument forwarding:
- Exit-code behavior:
- PowerShell dependency removed: Yes/No

## 5. Verification
- cargo fmt:
- cargo check:
- cargo clippy:
- cargo test:
- release build:
- package/install test:

## 6. Signing and SmartScreen
- Signing configured: Yes/No
- Signature verification:
- Remaining SmartScreen limitations:

## 7. Known limitations / follow-up
- ...
```

Không ghi “pass” cho lệnh chưa chạy. Nếu môi trường không có tool, ghi `NOT RUN` và lý do.

---

## 18. Tham chiếu chính thức

- [The Cargo Book — Configuration and aliases](https://doc.rust-lang.org/cargo/reference/config.html)
- [The Cargo Book — Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html)
- [Microsoft — SignTool](https://learn.microsoft.com/en-us/windows/desktop/seccrypto/signtool)
- [Microsoft — SmartScreen reputation for Windows app developers](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
- [Microsoft — Code signing options for Windows app developers](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- [Microsoft — Choose a distribution path for your Windows app](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/choose-distribution-path)
- [GitHub Docs — Actions secrets](https://docs.github.com/en/actions/concepts/security/secrets)

---

## 19. Kết luận định hướng

Áp dụng mô hình **Rust Native Build System** làm chuẩn cho các project desktop Rust:

- Cargo làm nhiệm vụ build/test/check.
- Rust `xtask` điều phối workflow của project.
- `.cmd` chỉ là lớp tiện ích trên Windows, không gọi PowerShell.
- Tool chuyên biệt như Tailwind/installer vẫn có thể được dùng, nhưng phải pin version và được `xtask` kiểm soát.
- Packaging tách biệt khỏi source/build cache.
- Code signing là bước phát hành tùy chọn, dùng chứng chỉ hợp lệ và secret management an toàn.
- App updater runtime là module độc lập, không trộn với script cập nhật developer tools.

**Ưu tiên số một là migration không phá vỡ project hiện tại.** AI phải audit và giữ nguyên chức năng trước, chuẩn hóa cách thực thi sau; không được tạo một bộ template mới rồi bỏ qua hành vi mà project đang sử dụng.
