fn main() {
    // UI text is written in English with @tr(); lang/<locale>/LC_MESSAGES/*.po hold the
    // translations, bundled into the binary (no context: one entry per English string).
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).expect("failed to compile Slint UI");
    println!("cargo:rerun-if-changed=lang");

    // Windows: give the .exe its icon and file details (shown in Explorer / Task Manager).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "RSM Character Counter")
            .set("FileDescription", "RSM Character Counter")
            .set("LegalCopyright", "Copyright (C) 2025 eldomk");
        res.compile().expect("failed to embed Windows resources");
    }
}
