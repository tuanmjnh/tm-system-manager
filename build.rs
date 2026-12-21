fn main() {
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let icon = "assets/icons/icon.ico";
    if !std::path::Path::new(icon).exists() {
        println!(
            "cargo:warning={icon} not found; run scripts/build-icons.ps1 to embed the app icon."
        );
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon);
    resource.set("FileDescription", "TM System Manager");
    resource.set("ProductName", "TM System Manager");
    resource.set("OriginalFilename", "tm-system-manager.exe");
    resource.set("CompanyName", "TM");
    resource.set("FileVersion", &version);
    resource.set("ProductVersion", &version);

    if let Err(error) = resource.compile() {
        println!("cargo:warning=Could not embed Windows icon and metadata: {error}");
    }
}
