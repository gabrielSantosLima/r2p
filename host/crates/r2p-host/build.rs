fn main() {
    if cfg!(target_os = "windows") {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
        let icon = std::path::Path::new(&manifest_dir)
            .join("../../../assets/logo.ico")
            .canonicalize()
            .expect("assets/logo.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon(icon.to_str().expect("icon path"));
        res.set("FileDescription", "r2p Host");
        res.set("ProductName", "r2p Host");
        res.set("OriginalFilename", "r2p-host.exe");
        res.compile().expect("compile Windows resources");
    }
}
