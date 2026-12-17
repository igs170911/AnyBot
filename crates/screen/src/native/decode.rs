//! A screenshot file of the driver as pixels.

use crate::backend::{Error, Result};
use crate::frame::Frame;

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(why.to_string())
}

/// A screenshot file of the driver as pixels.
pub(crate) fn decode_png(bytes: &[u8]) -> Result<Frame> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // a picture with few colours (an empty virtual desktop) comes with a palette: its pixels are spelled out
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(failed)?;
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or_else(|| failed("png too big"))?
    ];
    let info = reader.next_frame(&mut buf).map_err(failed)?;
    let px = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => px
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Indexed => return Err(failed("indexed png")),
    };
    Ok(Frame {
        w: info.width,
        h: info.height,
        rgba,
    })
}
