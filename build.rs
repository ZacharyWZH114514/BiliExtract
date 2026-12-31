fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "BiliExtract");
    res.set("FileDescription", "BiliExtract - Bilibili Video Extractor");
    res.set("OriginalFilename", "BiliExtract.exe");
    res.set("ProductVersion", "1.2.1");
    res.set("FileVersion", "1.2.1");
    res.set("InternalName", "BiliExtract");
    res.set(
        "LegalCopyright",
        "For personal use. Third-party components retain their licenses.",
    );
    if let Err(err) = res.compile() {
        println!("cargo:warning=Windows resource compilation skipped: {err}");
    }
}
