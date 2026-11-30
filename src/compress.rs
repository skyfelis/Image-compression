use image::GenericImageView;
use image::codecs::avif::AvifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::{Rgb, RgbImage};
use oxipng;
use std::fs::File; // ← ファイル先頭の use に追加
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
    /// 出力ファイルの拡張子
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

pub fn compress(
    input: &str,
    output: &str,
    settings: &Settings,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    // ← 手順3でここに中身を入れる
    let mut img = image::open(input)?;
    let mut resized = false;
    let mut kept_original = false;

    if let Some(max) = settings.max_size {
        let (width, height) = img.dimensions();
        if width > max || height > max {
            img = img.resize(max, max, image::imageops::FilterType::Lanczos3);
            resized = true;
        }
    }
    match settings.format {
        Format::Jpeg => {
            // 今の 24〜27行目をそのまま中に入れる
            let rgb = flatten_on_white(&img);
            let mut file = File::create(output)?;
            let mut encoder = JpegEncoder::new_with_quality(&mut file, settings.quality);
            encoder.encode_image(&rgb)?;
        }
        Format::Png => {
            // ① メモリ上に PNG を書き出す
            let mut buf: Vec<u8> = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;

            // ② TODO: oxipng で最適化（optimize_from_memory と Options::from_preset）
            let optimized = oxipng::optimize_from_memory(&buf, &oxipng::Options::from_preset(3))?;

            // ③ TODO: ファイルに書き込む（ヒント: std::fs::write(パス, &バイト列)?）
            std::fs::write(output, &optimized)?;
        }
        Format::Webp => {
            let rgba = img.to_rgba8();
            let mut file = File::create(output)?;
            let encoder = webp::Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
            let webp_data = encoder.encode(settings.quality as f32); // 80% 品質でエンコード
            file.write_all(&webp_data)?;
        }
        Format::Avif => {
            let file = File::create(output)?;
            let encoder = AvifEncoder::new_with_speed_quality(file, 6, settings.quality);
            img.write_with_encoder(encoder)?;
        }
    }

    let before = std::fs::metadata(input)?.len();
    let mut after = std::fs::metadata(output)?.len();
    if (after > before) && !resized && (format_from_path(input) == Some(settings.format)) {
        std::fs::copy(input, output)?; // 元のほうが小さい場合はコピーする
        after = std::fs::metadata(output)?.len(); // コピー後のサイズを再取得
        kept_original = true;
    }

    Ok(Outcome {
        before,
        after,
        kept_original,
    })
}
