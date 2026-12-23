fn main() {
    println!("cargo:rerun-if-changed=icono.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("icono.ico");
    res.set("FileDescription", "Fluify");
    res.set("ProductName", "Fluify");
    res.compile().unwrap();
}
