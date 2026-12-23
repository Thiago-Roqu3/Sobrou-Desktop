fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/sobrou.ico");
        println!("cargo:rerun-if-changed=assets/sobrou.rc");
        embed_resource::compile("assets/sobrou.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
    slint_build::compile_with_config(
        "ui/main.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent".into()),
    )
    .unwrap();
}
