fn main() {
    println!("cargo:rerun-if-changed=packaging/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("packaging/icon.ico").set("ProductName", "Humcatch").set("FileDescription", "Humcatch");
        r.compile().expect("the Windows icon can be built");
    }
}
