fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "Windows All-in-One Utility")
        .set("FileDescription", "Utility Widgets")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "utility-widgets.exe")
        .set("InternalName", "utility-widgets")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0; changed for Windows All-in-One Utility");
    if let Err(e) = r.compile() {
        println!("cargo:warning=no icon: {e}");
    }
}
