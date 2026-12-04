//! What one live frame costs (decode of the driver's PNG, shrink, encode, size): a measurement, not a check,
//! on a made-up 2560x1440 desktop. `#[ignore]`d; run
//! `cargo test -p anybot-screen --test live_cost -- --ignored --nocapture` (add `--release` to compare).

use std::time::Instant;

use anybot_screen::{Frame, picture};

/// A desktop-like picture: a gradient wallpaper, flat windows and rows of text-like noise.
fn desktop(w: u32, h: u32) -> Frame {
    let mut f = Frame::new(w, h, [0, 0, 0, 255]);
    let mut seed: u32 = 12345;
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let (mut r, mut g, mut b) = ((x * 255 / w) as u8, (y * 255 / h) as u8, 140u8);
            if x > w / 8 && x < w * 7 / 8 && y > h / 10 && y < h * 9 / 10 {
                (r, g, b) = (245, 245, 247);
                if y % 28 < 16 && x % 14 < 9 {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let v = if (seed >> 24).is_multiple_of(3) {
                        30
                    } else {
                        245
                    };
                    (r, g, b) = (v, v, v);
                }
            }
            f.rgba[i..i + 3].copy_from_slice(&[r, g, b]);
        }
    }
    f
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

#[test]
#[ignore = "a measurement"]
fn one_live_frame_costs() {
    let big = desktop(2560, 1440);
    let png_in = {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, big.w, big.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .and_then(|mut w| w.write_image_data(&big.rgba))
            .expect("png");
        out
    };
    let t = Instant::now();
    let mut reader = png::Decoder::new(std::io::Cursor::new(&png_in))
        .read_info()
        .expect("png");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    reader.next_frame(&mut buf).expect("frame");
    println!(
        "driver png {} KB, decode {:.0} ms",
        png_in.len() / 1024,
        ms(t)
    );
    for _ in 0..3 {
        let t = Instant::now();
        let p = picture(&big);
        println!(
            "picture() {:.0} ms, {} KB ({}x{}, {})",
            ms(t),
            p.image.len() / 1024,
            p.w,
            p.h,
            p.mime
        );
        let t = Instant::now();
        let same = anybot_screen::picture_unless(&big, Some(p.fingerprint));
        println!("a still screen {:.0} ms (sent: {})", ms(t), same.is_some());
    }
}
