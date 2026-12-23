//! סיווג קבצים לפי סיומת.
pub const KINDS: &[(&str, &str, &str)] = &[
    ("document", "מסמכים", " doc docx odt rtf txt md pdf tex pages wps eml msg log "),
    ("spreadsheet", "גיליונות", " xls xlsx xlsm ods csv tsv numbers "),
    ("presentation", "מצגות", " ppt pptx odp key pps ppsx "),
    ("image", "תמונות", " jpg jpeg png gif webp bmp tif tiff svg heic heif raw cr2 nef arw dng psd ai ico xcf "),
    ("video", "סרטונים", " mp4 mkv avi mov wmv flv webm m4v mpg mpeg 3gp ts "),
    ("audio", "מוזיקה ושמע", " mp3 flac wav m4a aac ogg opus wma aiff aif mid midi "),
    ("archive", "ארכיונים", " zip rar 7z tar gz bz2 xz iso cab tgz "),
    ("code", "קוד", " js jsx ts tsx py rs go java kt c h cpp hpp cs php rb swift html htm css scss sql sh bat ps1 lua dart vue svelte r m pl gd ino json xml yaml yml toml ini cfg ipynb "),
    ("ebook", "ספרים", " epub mobi azw3 fb2 djvu "),
    ("design", "עיצוב ותלת־ממד", " fig sketch xd indd blend obj fbx stl gltf glb dwg dxf skp step 3ds max "),
    ("app", "תוכנות", " exe msi apk appx msix dmg deb jar dll "),
    ("font", "גופנים", " ttf otf woff woff2 "),
];

pub fn kind_of(ext: &str) -> &'static str {
    if ext.is_empty() {
        return "other";
    }
    let k = format!(" {ext} ");
    KINDS.iter().find(|(_, _, e)| e.contains(&k)).map(|x| x.0).unwrap_or("other")
}
pub fn kind_he(kind: &str) -> &'static str {
    KINDS.iter().find(|x| x.0 == kind).map(|x| x.1).unwrap_or("אחר")
}

pub fn is_temp(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("~$") || n.starts_with(".~") || [".tmp", ".temp", ".crdownload", ".part", ".partial", ".download", ".opdownload", ".!ut"].iter().any(|e| n.ends_with(e))
}
pub fn is_system_file(name: &str) -> bool {
    matches!(name.to_lowercase().as_str(), "desktop.ini" | "thumbs.db" | "ntuser.dat" | ".ds_store" | "pagefile.sys" | "hiberfil.sys" | "swapfile.sys")
}

pub fn mime_of(ext: &str) -> &'static str {
    match ext {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}
