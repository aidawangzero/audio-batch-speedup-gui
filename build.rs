fn main() {
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app_icon.ico");
        res.set("FileDescription", "音频批量调速工具 (Audio Batch Tempo Adjuster)");
        res.set("ProductName", "音频批量调速工具");
        res.set("LegalCopyright", "Copyright (C) 2026");
        if let Err(e) = res.compile() {
            eprintln!("cargo:warning=Failed to compile windows resource: {e}");
        }
    }
}
