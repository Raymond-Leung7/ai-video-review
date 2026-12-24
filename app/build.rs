fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=index.html");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("icon.ico").set("FileDescription", "Review").set("ProductName", "Review").set("OriginalFilename", "Review.exe").set_language(0x0409);
    r.compile().expect("图标没编进去");
}
