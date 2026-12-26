fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/bellwater.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/bellwater.ico")
            .set("ProductName", "The World After Us")
            .set("FileDescription", "The World After Us")
            .set("OriginalFilename", "world-after-us.exe")
            .set(
                "LegalCopyright",
                "Copyright 2026 The World After Us contributors",
            )
            .compile()
            .expect("embed Windows icon and version information");
    }
}
