fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");
        let icon_path = std::path::Path::new("assets/icon.ico");
        if !icon_path.exists() {
            println!("cargo:warning=Icon tidak ditemukan di crates/gpui-app/assets/icon.ico");
            return;
        }

        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Kumori Studio");
        res.set("FileDescription", "Kumori Studio Desktop Audio Visualizer");
        res.set("LegalCopyright", "Kumori (@kumori_music_work)");
        res.set_icon_with_id("assets/icon.ico", "1");

        if let Err(e) = res.compile() {
            panic!("Gagal compile Windows resource: {e}");
        }
    }
}
