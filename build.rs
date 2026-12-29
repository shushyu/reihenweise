// Unter Windows: Icon und Metadaten in die .exe einbetten.
fn main() {
    println!("cargo:rerun-if-changed=packaging/icons/reihenweise.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/icons/reihenweise.ico");
        res.set("ProductName", "reihenweise");
        res.set("FileDescription", "reihenweise – Stapelspiel");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows-Ressourcen nicht eingebettet: {e}");
        }
    }
}
