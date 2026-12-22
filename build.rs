//! Gives Hush.exe its icon, version and manifest.
fn main() {
    println!("cargo:rerun-if-changed=app/hush.ico");
    println!("cargo:rerun-if-changed=app/hush.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("app/hush.ico").set_manifest_file("app/hush.manifest");
    r.set("ProductName", "Hush").set("FileDescription", "Hush").set("LegalCopyright", "GPL-3.0").set("OriginalFilename", "Hush.exe");
    r.compile().expect("resources");
}
