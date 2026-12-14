fn main() {
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resources = winresource::WindowsResource::new();
        resources.set_icon("assets/icons/icon.ico");
        resources
            .compile()
            .expect("failed to embed the application icon");
    }
}
