fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-env-changed=AR");
    let is_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if !is_windows || !std::path::Path::new("assets/app.ico").exists() {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/app.ico");
    res.set("FileDescription", "Calendar Widget");
    res.set("ProductName", "Calendar Widget");
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed the app icon: {e}");
    }
}
