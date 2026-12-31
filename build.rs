fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_bundled_translations("translations")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    // The release tag (YYYYMMdd-HHmm), given by install.sh.
    let version = std::env::var("JIMAKU_VERSION").ok().filter(|v| !v.is_empty());
    println!("cargo:rerun-if-env-changed=JIMAKU_VERSION");
    println!("cargo:rustc-env=JIMAKU_VERSION={}", version.as_deref().unwrap_or("development"));
    println!("cargo:rerun-if-changed=translations");
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint UI must compile");
    #[cfg(windows)]
    winresource::WindowsResource::new().set_icon("packaging/windows/jimaku.ico").set("FileDescription", "Jimaku").compile().expect("the icon can be added");
}
