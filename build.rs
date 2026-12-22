//! Gives Aphelion.exe its icon, version and manifest.
fn main() {
    println!("cargo:rerun-if-changed=app/aphelion.ico");
    println!("cargo:rerun-if-changed=app/aphelion.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("app/aphelion.ico").set_manifest_file("app/aphelion.manifest");
    r.set("ProductName", "Aphelion").set("FileDescription", "Aphelion").set("LegalCopyright", "GPL-3.0").set("OriginalFilename", "Aphelion.exe");
    r.compile().expect("resources");
}
