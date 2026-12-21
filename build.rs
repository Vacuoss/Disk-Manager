fn main() {
    println!("cargo:rerun-if-changed=assets/disk_manager.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/disk_manager.ico")
            .set("ProductName", "Disk Manager")
            .set("FileDescription", "Disk Manager")
            .set("OriginalFilename", "DiskManager.exe");
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
            && std::env::var("HOST") != std::env::var("TARGET")
        {
            res.set_windres_path("x86_64-w64-mingw32-windres")
                .set_ar_path("x86_64-w64-mingw32-ar");
        }
        res.compile()
            .expect("Failed to embed Windows application icon");
    }
}
