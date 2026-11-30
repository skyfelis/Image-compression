use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ExtendedColorType, Rgba, RgbaImage};

type C = [f32; 4];

fn rounded_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 { return false; }
    let cx = x.clamp(x0 + r, x1 - r);
    let cy = y.clamp(y0 + r, y1 - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}
fn capsule(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> bool {
    let (px, py, dx, dy) = (x - ax, y - ay, bx - ax, by - ay);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * t).powi(2) + (py - dy * t).powi(2) <= r * r
}
fn tri(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let s = |p: (f32, f32), q: (f32, f32)| (x - q.0) * (p.1 - q.1) - (p.0 - q.0) * (y - q.1);
    let (d1, d2, d3) = (s(a, b), s(b, c), s(c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}
fn hex(r: u8, g: u8, b: u8) -> C { [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0] }

// 256x256 の座標系で描く
fn sample(x: f32, y: f32) -> C {
    let white = [1.0, 1.0, 1.0, 1.0];
    let blue = hex(37, 99, 235);
    let sky = hex(191, 219, 254);
    // 背景：角丸の正方形、上が明るく下が濃い青のグラデーション
    if !rounded_rect(x, y, 8.0, 8.0, 248.0, 248.0, 56.0) { return [0.0; 4]; }
    let t = ((y - 8.0) / 240.0).clamp(0.0, 1.0);
    let (top, bot) = (hex(59, 130, 246), hex(29, 78, 216));
    let mut c = [top[0] + (bot[0] - top[0]) * t, top[1] + (bot[1] - top[1]) * t, top[2] + (bot[2] - top[2]) * t, 1.0];
    // 左右の矢印（> と <）
    let r = 9.0;
    if capsule(x, y, 34.0, 92.0, 62.0, 128.0, r) || capsule(x, y, 34.0, 164.0, 62.0, 128.0, r)
        || capsule(x, y, 222.0, 92.0, 194.0, 128.0, r) || capsule(x, y, 222.0, 164.0, 194.0, 128.0, r) {
        c = white;
    }
    // 写真のカード
    let (cx0, cy0, cx1, cy1) = (84.0, 70.0, 172.0, 186.0);
    if rounded_rect(x, y, cx0, cy0, cx1, cy1, 14.0) {
        c = white;
        // カードの中：空・太陽・山
        let inner = rounded_rect(x, y, cx0 + 10.0, cy0 + 10.0, cx1 - 10.0, cy1 - 10.0, 8.0);
        if inner {
            c = sky;
            if (x - 146.0).powi(2) + (y - 104.0).powi(2) <= 11.0f32.powi(2) { c = blue; }
            if tri(x, y, (94.0, 176.0), (124.0, 124.0), (154.0, 176.0)) { c = blue; }
            if tri(x, y, (124.0, 176.0), (146.0, 140.0), (162.0, 176.0)) { c = hex(29, 78, 216); }
        }
    }
    c
}

fn render(size: u32) -> RgbaImage {
    let ss = 4; // 1ピクセルを 4x4 に分けて平均（輪郭を滑らかにする）
    let scale = 256.0 / size as f32;
    let mut img = RgbaImage::new(size, size);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..ss {
                for sx in 0..ss {
                    let x = (px as f32 + (sx as f32 + 0.5) / ss as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / ss as f32) * scale;
                    let c = sample(x, y);
                    acc[0] += c[0] * c[3]; acc[1] += c[1] * c[3]; acc[2] += c[2] * c[3]; acc[3] += c[3];
                }
            }
            let n = (ss * ss) as f32;
            let a = acc[3] / n;
            let px_c = if a > 0.0 {
                [acc[0] / acc[3], acc[1] / acc[3], acc[2] / acc[3], a]
            } else { [0.0; 4] };
            img.put_pixel(px, py, Rgba(px_c.map(|v| (v * 255.0).round() as u8)));
        }
    }
    img
}

fn main() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icon");
    std::fs::create_dir_all(&out).unwrap();
    let big = render(256);
    big.save(out.join("shibori.png")).unwrap();
    // ICO：小さいサイズも、縮小ではなく直接描いたほうがきれい
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let imgs: Vec<RgbaImage> = sizes.iter().map(|&s| if s == 256 { big.clone() } else { render(s) }).collect();
    let frames: Vec<IcoFrame> = imgs.iter().map(|im| IcoFrame::as_png(im.as_raw(), im.width(), im.height(), ExtendedColorType::Rgba8).unwrap()).collect();
    let f = std::fs::File::create(out.join("shibori.ico")).unwrap();
    IcoEncoder::new(f).encode_images(&frames).unwrap();
}
