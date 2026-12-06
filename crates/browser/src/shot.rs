//! `screenshot`: the page as a PNG or JPEG (the smaller) with a numbered box on every element
//! (FR-br-8), saved as a temporary file the chat shows (removed after a week).

use anybot_store::NewFile;
use anybot_tools::{ToolContext, ToolOutput};
use base64::Engine;
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::page::Page;
use crate::read::scan;
use crate::words;

/// Pages wider than this are scaled down (FR-br-8).
pub const MAX_WIDTH: f64 = 1280.0;
/// Pages taller than this are cut (FR-br-8).
pub const MAX_HEIGHT: f64 = 4000.0;

pub(crate) const BOXES: &str = include_str!("js/shot.js");
pub(crate) const MASK: &str = include_str!("js/mask.js");

/// Turn the black blocks over password and card fields on or off (FR-sec-12).
async fn mask(page: &Page, on: bool) -> Result<Value> {
    let common = crate::page::COMMON;
    page.evaluate(&format!(
        "(function(){{var AB={common};return ({MASK})({on});}})()"
    ))
    .await
}

/// The part of a page of `w`×`h` that is shot, and the scale it is shot at.
pub fn clip_of(w: f64, h: f64) -> (f64, f64, f64) {
    let w = w.max(1.0);
    let scale = if w > MAX_WIDTH { MAX_WIDTH / w } else { 1.0 };
    (w, h.clamp(1.0, MAX_HEIGHT), scale)
}

/// Width and height of a PNG, from its header.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || bytes[..8] != [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a] {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    Some((be(16), be(20)))
}

/// JPEG quality of the second copy of a shot (1 to 100).
const JPEG_QUALITY: u32 = 85;

async fn shoot(page: &Page, params: Value) -> Result<Vec<u8>> {
    let data = page.cmd("Page.captureScreenshot", params).await?;
    let b64 = data.get("data").and_then(Value::as_str).unwrap_or("");
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| Error::Other(words::SHOT_NOTHING.to_owned()))
}

/// The page as a PNG and as a JPEG of the same part.
async fn capture(page: &Page, boxes: bool) -> Result<(Vec<u8>, Vec<u8>)> {
    if boxes {
        // numbers the elements the same way read does, then draws them
        scan(page, None).await?;
        page.evaluate(&format!("({BOXES})(true)")).await?;
    }
    // password and card fields are covered whether or not the boxes are drawn
    let masked = mask(page, true).await;
    let shot = async {
        let m = page.cmd("Page.getLayoutMetrics", json!({})).await?;
        let size = |k: &str| {
            m.pointer(&format!("/cssContentSize/{k}"))
                .and_then(Value::as_f64)
                .unwrap_or(1.0)
        };
        let (w, h, scale) = clip_of(size("width"), size("height"));
        let clip = json!({ "x": 0, "y": 0, "width": w, "height": h, "scale": scale });
        let png = json!({ "format": "png", "clip": clip, "captureBeyondViewport": true });
        let jpeg = json!({ "format": "jpeg", "quality": JPEG_QUALITY, "clip": clip,
            "captureBeyondViewport": true });
        Ok::<_, Error>((shoot(page, png).await?, shoot(page, jpeg).await.ok()))
    }
    .await;
    if masked.is_ok() {
        let _ = mask(page, false).await;
    }
    if boxes {
        // the boxes are never left on the page, whether the shot worked or not
        let _ = page.evaluate(&format!("({BOXES})(false)")).await;
    }
    let (png, jpeg) = shot?;
    Ok((png, jpeg.unwrap_or_default()))
}

/// The smaller of the two copies of a shot, and its file extension; an empty
/// JPEG (the second capture failed) means the PNG.
fn smaller(png: Vec<u8>, jpeg: Vec<u8>) -> (Vec<u8>, &'static str) {
    if !jpeg.is_empty() && jpeg.len() < png.len() {
        (jpeg, "jpg")
    } else {
        (png, "png")
    }
}

/// Take the shot and hand it to the chat as a file.
pub async fn screenshot(page: &Page, ctx: &ToolContext, boxes: bool) -> Result<ToolOutput> {
    let (png, jpeg) = capture(page, boxes).await?;
    deliver(ctx, png, jpeg, boxes).await
}

/// Hand a shot (a PNG, and a JPEG of it when there is one) to the chat as a file.
pub(crate) async fn deliver(
    ctx: &ToolContext,
    png: Vec<u8>,
    jpeg: Vec<u8>,
    boxes: bool,
) -> Result<ToolOutput> {
    let (w, h) = png_size(&png).ok_or_else(|| Error::Other(words::SHOT_NOTHING.to_owned()))?;
    let dir = ctx.db.files_folder();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    let (bytes, ext) = smaller(png, jpeg);
    let tmp = dir.join(format!(
        "tmp-shot-{}-{}",
        ctx.thread_id,
        ctx.call_id.replace('/', "_")
    ));
    tokio::fs::write(&tmp, &bytes)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    let new = NewFile {
        name: format!("screenshot-{}.{ext}", ctx.call_id.replace('/', "_")),
        bot_id: ctx.bot_id,
        thread_id: Some(ctx.thread_id),
        machine: "host".to_owned(),
    };
    let row = ctx
        .db
        .import_temp_file(tmp, new, true)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    let detail = json!({ "kind": "file", "file": {
        "id": row.id, "name": row.name, "bytes": row.bytes, "mime": row.mime,
        "kind": row.kind, "sha256": row.sha256,
    } });
    let text = words::shot_done(&row.name, u64::from(w), u64::from(h), boxes);
    Ok(ToolOutput::ok(text).with_detail(detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-br-8
    #[test]
    fn a_wide_page_is_scaled_down_and_a_tall_one_is_cut() {
        assert_eq!(clip_of(800.0, 600.0), (800.0, 600.0, 1.0));
        let (w, h, s) = clip_of(2560.0, 9000.0);
        assert_eq!((w, h), (2560.0, 4000.0));
        assert!((s - 0.5).abs() < 1e-9);
        assert_eq!(clip_of(0.0, 0.0), (1.0, 1.0, 1.0));
    }

    #[test]
    fn the_smaller_copy_is_stored() {
        assert_eq!(smaller(vec![0; 10], vec![0; 4]), (vec![0; 4], "jpg"));
        assert_eq!(smaller(vec![0; 10], vec![0; 40]).1, "png");
        assert_eq!(smaller(vec![0; 10], vec![]).1, "png");
    }

    #[test]
    fn the_size_of_a_png_is_read_from_its_header() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&1280u32.to_be_bytes());
        png.extend_from_slice(&720u32.to_be_bytes());
        assert_eq!(png_size(&png), Some((1280, 720)));
        assert_eq!(png_size(b"not a png at all, just text........"), None);
        assert_eq!(png_size(&png[..10]), None);
    }
}
