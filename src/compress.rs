//! 圧縮処理の本体。CLI と GUI の両方から使う（仕様は docs/SPEC.md の「圧縮処理」）

use image::codecs::avif::AvifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::{GenericImageView, Rgb, RgbImage};
use std::fs::File;
use std::io::Write;
use std::path::Path;

#[derive(Debug, PartialEq, Clone, Copy, Eq, Hash)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Avif,
}

impl Format {
    pub fn extension(&self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Webp => "webp",
            Format::Avif => "avif",
        }
    }
}

pub struct Settings {
    pub format: Format,
    pub quality: u8,
    pub max_size: Option<u32>,
}

pub struct Outcome {
    pub before: u64,
    pub after: u64,
    pub kept_original: bool,
}

/// 拡張子から形式を決める（大文字小文字は区別しない）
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

/// 透明部分を白背景に合成する。`to_rgb8()` はアルファを捨てるだけで、透明部分が黒くなるため
fn flatten_on_white(img: &image::DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let [r, g, b, a] = px.0;
        let alpha = a as f32 / 255.0;
        let blend = |c: u8| -> u8 { (c as f32 * alpha + 255.0 * (1.0 - alpha)).round() as u8 };
        out.put_pixel(x, y, Rgb([blend(r), blend(g), blend(b)]));
    }
    out
}

pub fn compress(
    input: &str,
    output: &str,
    settings: &Settings,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let mut img = image::open(input)?;
    let mut resized = false;

    if let Some(max) = settings.max_size {
        let (width, height) = img.dimensions();
        if width > max || height > max {
            img = img.resize(max, max, image::imageops::FilterType::Lanczos3);
            resized = true;
        }
    }

    match settings.format {
        Format::Jpeg => {
            let rgb = flatten_on_white(&img);
            let mut file = File::create(output)?;
            JpegEncoder::new_with_quality(&mut file, settings.quality).encode_image(&rgb)?;
        }
        Format::Png => {
            // oxipng はバイト列を受け取るので、いったんメモリ上に PNG を書き出す
            let mut buf: Vec<u8> = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
            let optimized = oxipng::optimize_from_memory(&buf, &oxipng::Options::from_preset(3))?;
            std::fs::write(output, &optimized)?;
        }
        Format::Webp => {
            // image クレートの WebP は可逆のみなので、非可逆の webp クレートを使う
            let rgba = img.to_rgba8();
            let encoder = webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
            let webp_data = encoder.encode(settings.quality as f32);
            File::create(output)?.write_all(&webp_data)?;
        }
        Format::Avif => {
            let file = File::create(output)?;
            let encoder = AvifEncoder::new_with_speed_quality(file, 6, settings.quality);
            img.write_with_encoder(encoder)?;
        }
    }

    let before = std::fs::metadata(input)?.len();
    let mut after = std::fs::metadata(output)?.len();
    let mut kept_original = false;
    if after > before && !resized && format_from_path(input) == Some(settings.format) {
        std::fs::copy(input, output)?;
        after = std::fs::metadata(output)?.len();
        kept_original = true;
    }

    Ok(Outcome {
        before,
        after,
        kept_original,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgba, RgbaImage};

    #[test]
    fn format_from_path_cases() {
        assert_eq!(format_from_path("a.jpg"), Some(Format::Jpeg));
        assert_eq!(format_from_path("a.JPEG"), Some(Format::Jpeg));
        assert_eq!(format_from_path("dir/a.png"), Some(Format::Png));
        assert_eq!(format_from_path("a.WebP"), Some(Format::Webp));
        assert_eq!(format_from_path("a.avif"), Some(Format::Avif));
        assert_eq!(format_from_path("a.gif"), None);
        assert_eq!(format_from_path("noext"), None);
    }

    #[test]
    fn extension_round_trips() {
        for f in [Format::Jpeg, Format::Png, Format::Webp, Format::Avif] {
            let name = format!("x.{}", f.extension());
            assert_eq!(format_from_path(&name), Some(f));
        }
    }

    #[test]
    fn flatten_on_white_blends_alpha() {
        let mut img = RgbaImage::new(3, 1);
        img.put_pixel(0, 0, Rgba([0, 0, 0, 0])); // 透明な黒 → 白
        img.put_pixel(1, 0, Rgba([10, 20, 30, 255])); // 不透明 → そのまま
        img.put_pixel(2, 0, Rgba([0, 0, 0, 128])); // 半透明の黒 → 灰色
        let out = flatten_on_white(&DynamicImage::ImageRgba8(img));
        assert_eq!(out.get_pixel(0, 0), &Rgb([255, 255, 255]));
        assert_eq!(out.get_pixel(1, 0), &Rgb([10, 20, 30]));
        assert_eq!(out.get_pixel(2, 0), &Rgb([127, 127, 127]));
    }
}
