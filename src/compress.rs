use image::{Rgb, RgbImage};
use std::path::Path;
#[derive(Debug, PartialEq)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Avif,
}

pub fn format_from_path(path: &str) -> Option<Format> {
    let ext = Path::new(path).extension()?.to_str()?.to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => Some(Format::Jpeg),
        "png" => Some(Format::Png),
        "webp" => Some(Format::Webp),
        "avif" => Some(Format::Avif),
        _ => None,
    }
}

/// 透明部分を白背景に合成して RGB 画像にする
pub fn flatten_on_white(img: &image::DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = RgbImage::new(w, h); // 真っ黒の新しい画像

    // enumerate_pixels() は (x, y, &ピクセル) を順番に返す
    for (x, y, px) in rgba.enumerate_pixels() {
        let [r, g, b, a] = px.0; // px.0 は [u8; 4] の配列
        let alpha = a as f32 / 255.0;
        let blend = |c: u8| -> u8 { (c as f32 * alpha + 255.0 * (1.0 - alpha)).round() as u8 };
        out.put_pixel(x, y, Rgb([blend(r), blend(g), blend(b)]));
    }
    out
}
