// Runs before the app is built.
fn main() {
    // Turns the .slint design files into Rust code, with the fonts packed inside the app.
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/tadock.slint", config).expect("the design files have a mistake");

    // Gives TaDock.exe its icon, name and version.
    println!("cargo:rerun-if-changed=ui/tadock.ico");
    println!("cargo:rerun-if-changed=windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("ui/tadock.ico")
            .set("ProductName", "TaDock")
            .set("FileDescription", "TaDock")
            .set("OriginalFilename", "TaDock.exe")
            .set("LegalCopyright", "Pauline Xavier Estira")
            .set_manifest_file("windows.manifest")
            .compile()
            .expect("the icon could not be added");
    }
}
