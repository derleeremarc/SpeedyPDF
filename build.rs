fn main() {
    // `mobile`: Android und iOS (Touch, keine Fenster, asynchrone Dateiauswahl)
    println!("cargo:rustc-check-cfg=cfg(mobile)");
    if matches!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("android") | Ok("ios")) {
        println!("cargo:rustc-cfg=mobile");
    }
    println!("cargo:rerun-if-changed=assets/speedypdf.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/speedypdf.ico")
            .set("FileDescription", "SpeedyPDF")
            .set("ProductName", "SpeedyPDF")
            .set("CompanyName", "SpeedyPDF")
            .set("LegalCopyright", "SpeedyPDF");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Icon konnte nicht eingebettet werden: {e}");
        }
    }
}
