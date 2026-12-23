use std::{env, fs, path::Path};

/// מטמיע את קובצי הממשק ואת משאבי Windows (אייקון, גרסה, מניפסט) בקובץ ההפעלה.
fn main() {
    println!("cargo:rerun-if-changed=../ui/build");
    println!("cargo:rerun-if-changed=../installer/sadrana.ico");
    let ui = Path::new("../ui/build").canonicalize();
    let mut s = String::from("pub const ASSETS: &[(&str, &[u8])] = &[\n");
    if let Ok(ui) = &ui {
        let mut v: Vec<_> = fs::read_dir(ui).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
        v.sort();
        for p in v {
            s += &format!("(\"{}\", include_bytes!(r\"{}\")),\n", p.file_name().unwrap().to_string_lossy(), p.display());
        }
    }
    s += "];\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"), s).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        assert!(ui.is_ok(), "יש לבנות קודם את הממשק: cd ui && npm run build");
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../installer/sadrana.ico")
            .set("ProductName", "סדרנא")
            .set("FileDescription", "סדרנא")
            .set("CompanyName", "Sadrana")
            .set("OriginalFilename", "Sadrana.exe")
            .set("LegalCopyright", "Sadrana")
            .set_language(0x040D)
            .set_manifest(include_str!("app.manifest"));
        r.compile().expect("resources");
    }
}
