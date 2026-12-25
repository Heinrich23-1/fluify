fn main() {
    println!("cargo:rerun-if-changed=icono.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        // La biblioteca de sonido de esta PC puede pedir un sistema más nuevo que el de destino.
        println!("cargo:rustc-link-arg-bins=-Wl,--allow-shlib-undefined");
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("icono.ico");
    res.set("FileDescription", "Fluify");
    res.set("ProductName", "Fluify");
    res.compile().unwrap();
}
