fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_default_translation_context(slint_build::DefaultTranslationContext::None)
        .with_bundled_translations("ui/translations");
    println!("cargo:rerun-if-changed=ui/translations");
    slint_build::compile_with_config("ui/app.slint", config).expect("the UI must compile");

    // Icon and version that Windows shows for the file.
    println!("cargo:rerun-if-changed=ui/brand/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("ui/brand/icon.ico")
        .set("ProductName", "Loudroom")
        .set("FileDescription", "Loudroom")
        .compile()
        .expect("the Windows resources must compile");
}
