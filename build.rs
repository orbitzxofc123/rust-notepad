fn main() {
    println!("cargo:rerun-if-changed=assets/rusty-notepad.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/rusty-notepad.ico")
        .set("ProductName", "Rusty Notepad")
        .set("FileDescription", "Rusty Notepad")
        .compile().expect("Failed to embed Windows app icon");
}
