//! Icon and version details for Windows Explorer.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "Open TRscreen").set("FileDescription", "Open TRscreen");
    if let Err(e) = r.compile() {
        panic!("the icon could not be added: {e}");
    }
}
