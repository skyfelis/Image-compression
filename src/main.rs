use image::codecs::avif::AvifEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::{GenericImageView, Rgb, RgbImage};
use oxipng;
use std::fs::File; // ← ファイル先頭の use に追加
use std::io::Write;
use std::path::Path;
#[derive(Debug, PartialEq)]
enum Format {
    Jpeg,
    Png,
    Webp,
    Avif,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 引数を Vec<String> に集める。args[0] はプログラム名
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("使い方: imgc <入力> <出力> [最大サイズ]"); // eprintln! はエラー出力（stderr）に書く
        std::process::exit(1);
    }
    let input = &args[1];
    let output = &args[2];
    let format = format_from_path(output).ok_or("対応していない拡張子です")?;
    let mut img = image::open(input)?;
    let mut resized = false;

    if let Some(s) = args.get(3) {
        let max: u32 = s.parse()?;
        let (width, height) = img.dimensions();
        if width > max || height > max {
            img = img.resize(max, max, image::imageops::FilterType::Lanczos3);
            resized = true;
        }
    }
    match format {
        Format::Jpeg => {
            // 今の 24〜27行目をそのまま中に入れる
            let rgb = flatten_on_white(&img);
            let mut file = File::create(output)?;
            let mut encoder = JpegEncoder::new_with_quality(&mut file, 80);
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
            let webp_data = encoder.encode(80.0); // 80% 品質でエンコード
            file.write_all(&webp_data)?;
        }
        Format::Avif => {
            let file = File::create(output)?;
            let encoder = AvifEncoder::new_with_speed_quality(file, 6, 80);
            img.write_with_encoder(encoder)?;
        }
    }

    let before = std::fs::metadata(input)?.len();
    let mut after = std::fs::metadata(output)?.len();
    if (after > before) && !resized && (format_from_path(input) == Some(format)) {
        std::fs::copy(input, output)?; // 元のほうが小さい場合はコピーする
        after = std::fs::metadata(output)?.len(); // コピー後のサイズを再取得
        eprintln!("元のほうが小さいのでコピーしました");
    }
    let ratio = (1.0 - after as f64 / before as f64) * 100.0;
    println!("{} -> {} bytes ({:.1}% 削減)", before, after, ratio); // {:.1} は小数点以下1桁で表示

    Ok(()) // 最後まで来たら「成功・中身なし」を返す
}

fn format_from_path(path: &str) -> Option<Format> {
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
fn flatten_on_white(img: &image::DynamicImage) -> RgbImage {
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
