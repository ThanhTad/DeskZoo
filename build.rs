//! Gives the Windows executables their icon and version details, so Explorer
//! and Task Manager show "DeskZoo" with the cat icon instead of a bare file name.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=packaging/windows/deskzoo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("packaging/windows/deskzoo.ico")
        .set("ProductName", "DeskZoo")
        .set("FileDescription", "DeskZoo")
        .set(
            "LegalCopyright",
            "MIT license. Based on Khoai Fish by khoai-tay-lab.",
        );
    // A missing resource compiler should cost the icon, not the whole build.
    if let Err(error) = resource.compile() {
        println!("cargo:warning=could not embed the Windows icon: {error}");
    }
}
