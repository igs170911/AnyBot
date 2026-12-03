//! The kind and media type of a file, from its first bytes; the extension
//! only when the bytes say nothing.

/// Kinds the files page filters by.
pub const KINDS: [&str; 6] = ["image", "doc", "sheet", "code", "media", "other"];

const CODE: &[&str] = &[
    "rs", "ts", "tsx", "js", "jsx", "mjs", "py", "go", "java", "c", "h", "cpp", "hpp", "cs", "rb",
    "php", "sh", "bash", "zsh", "sql", "json", "yaml", "yml", "toml", "xml", "html", "htm", "css",
    "scss", "lua", "kt", "swift", "svg", "ini", "conf", "lock", "vue", "diff", "patch", "mmd",
    "ipynb",
];
const IMAGE: &[&str] = &["avif", "bmp", "ico"];
const DOC: &[&str] = &[
    "md", "markdown", "txt", "pdf", "doc", "docx", "rtf", "odt", "log", "tex", "ppt", "pptx", "odp",
];
const SHEET: &[&str] = &["csv", "tsv", "xls", "xlsx", "ods"];
const MEDIA: &[&str] = &[
    "mp3", "wav", "ogg", "m4a", "flac", "aac", "opus", "mp4", "webm", "mov", "mkv", "avi",
];

fn ext(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

/// The media type a browser can show a file with, by its extension.
fn mime_by_ext(e: &str) -> Option<&'static str> {
    Some(match e {
        "md" | "markdown" => "text/markdown",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "html" | "htm" => "text/html",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "diff" | "patch" => "text/x-diff",
        "mmd" => "text/vnd.mermaid",
        "ipynb" => "application/x-ipynb+json",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "ppt" => "application/vnd.ms-powerpoint",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "doc" => "application/msword",
        "rtf" => "application/rtf",
        "webm" => "video/webm",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xls" => "application/vnd.ms-excel",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "zip" => "application/zip",
        _ => return None,
    })
}

fn looks_text(head: &[u8]) -> bool {
    if head.contains(&0) {
        return false;
    }
    // a cut multi-byte character at the end of the sample is fine
    match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    }
}

/// `(kind, media type)` of a file whose first bytes are `head`.
pub fn detect(head: &[u8], name: &str) -> (&'static str, String) {
    let sniffed = if head.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(("image", "image/png"))
    } else if head.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(("image", "image/jpeg"))
    } else if head.starts_with(b"GIF8") {
        Some(("image", "image/gif"))
    } else if head.len() > 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(("image", "image/webp"))
    } else if head.starts_with(b"%PDF") {
        Some(("doc", "application/pdf"))
    } else if head.starts_with(b"ID3") || head.starts_with(&[0xff, 0xfb]) {
        Some(("media", "audio/mpeg"))
    } else if head.starts_with(b"OggS") {
        Some(("media", "audio/ogg"))
    } else if head.len() > 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WAVE" {
        Some(("media", "audio/wav"))
    } else if head.len() > 12 && &head[4..8] == b"ftyp" {
        Some(match &head[8..12] {
            b"avif" | b"avis" => ("image", "image/avif"),
            b"qt  " => ("media", "video/quicktime"),
            b"M4A " => ("media", "audio/mp4"),
            _ => ("media", "video/mp4"),
        })
    } else {
        None
    };
    if let Some((k, m)) = sniffed {
        return (k, m.to_owned());
    }
    let e = ext(name);
    let by = |list: &[&str]| list.contains(&e.as_str());
    let kind = if by(IMAGE) {
        "image"
    } else if by(SHEET) {
        "sheet"
    } else if by(DOC) {
        "doc"
    } else if by(MEDIA) {
        "media"
    } else if by(CODE) {
        "code"
    } else if looks_text(head) && !head.is_empty() {
        "doc"
    } else {
        "other"
    };
    let mime = mime_by_ext(&e).map_or_else(
        || {
            if looks_text(head) && !head.is_empty() {
                "text/plain".to_owned()
            } else {
                "application/octet-stream".to_owned()
            }
        },
        str::to_owned,
    );
    (kind, mime)
}

#[cfg(test)]
mod tests {
    use super::detect;

    // FR-out-10
    #[test]
    fn bytes_win_over_the_name() {
        let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0];
        assert_eq!(detect(&png, "photo.txt").0, "image");
        assert_eq!(
            detect(b"%PDF-1.7", "x.bin"),
            ("doc", "application/pdf".into())
        );
        assert_eq!(detect(b"a,b\n1,2", "t.csv").0, "sheet");
        assert_eq!(detect(b"fn main() {}", "m.rs").0, "code");
        assert_eq!(detect(b"hello", "notes").0, "doc");
        assert_eq!(detect(&[0, 1, 2], "blob").0, "other");
        // named like a picture, but not one
        assert_eq!(detect(&[0, 1, 2], "fake.png").0, "other");
    }

    // FR-out-6
    #[test]
    fn newer_formats_are_known_by_name_and_brand() {
        assert_eq!(detect(b"\0\0\0\x1cftypavif\0\0", "a.avif").1, "image/avif");
        assert_eq!(
            detect(b"\0\0\0\x14ftypqt  \0\0", "a.mov").1,
            "video/quicktime"
        );
        assert_eq!(detect(b"\0\0\0\x18ftypisom\0\0", "a.mp4").1, "video/mp4");
        assert_eq!(detect(&[0, 1], "i.ico"), ("image", "image/x-icon".into()));
        assert_eq!(detect(b"--- a", "x.patch"), ("code", "text/x-diff".into()));
        assert_eq!(detect(b"graph TD", "g.mmd").1, "text/vnd.mermaid");
        assert_eq!(detect(&[0, 1], "s.pptx").0, "doc");
        assert_eq!(detect(b"{}", "n.ipynb").1, "application/x-ipynb+json");
        assert_eq!(detect(&[0], "a.opus").1, "audio/ogg");
        assert_eq!(detect(&[0], "a.aac").0, "media");
    }
}
