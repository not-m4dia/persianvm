use winresource::WindowsResource;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // Embed the application icon (assets/icon.ico) into the Windows executable.
    // The build stays successful even when a resource compiler is unavailable;
    // the icon is only a cosmetic resource.
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let icon_path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.ico");
        let mut res = WindowsResource::new();
        res.set_icon(icon_path);
        if let Err(error) = res.compile() {
            println!("cargo:warning=PersianVM icon could not be embedded: {error}");
        }
    }
}
