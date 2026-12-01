//! Makes sure `web/dist` exists so a fresh clone builds without Node.
//! If the built page is missing, a placeholder `index.html` is written there
//! (the directory is git-ignored); `npm run build` replaces it.

use std::fs;
use std::path::Path;

const PLACEHOLDER: &str = "<!doctype html><html lang=\"zh-Hant\"><head><meta charset=\"UTF-8\">\
<title>AnyBot</title></head><body><h1>AnyBot</h1>\
<p>web/dist was not built; run make run.</p></body></html>\n";

fn main() {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let index = dist.join("index.html");
    if !index.exists()
        && let Err(e) = fs::create_dir_all(&dist).and_then(|()| fs::write(&index, PLACEHOLDER))
    {
        println!("cargo:warning=cannot create placeholder web/dist: {e}");
    }
}
