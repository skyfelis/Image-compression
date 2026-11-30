mod compress; // compress.rs を読み込む
mod gui;
use compress::Settings;
use compress::format_from_path; // 短い名前で使えるようにする

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 引数を Vec<String> に集める。args[0] はプログラム名
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 1 {
        gui::run()?;
        return Ok(());
    }
    if args.len() < 3 {
        // eprintln! はエラー出力（stderr）に書く
        eprintln!("使い方: imgc <入力> <出力> [最大サイズ] [品質]");
        eprintln!("  最大サイズ: 長辺の最大ピクセル数。0 または省略でリサイズしない");
        eprintln!("  品質: 1〜100。省略すると 80");
        std::process::exit(1);
    }
    let input = &args[1];
    let output = &args[2];

    // 文字列 → 数値の変換は CLI 側の仕事
    // 最大サイズ：省略または 0 ならリサイズしない（品質だけ指定したいときは 0 を入れる）
    let max_size = match args.get(3) {
        Some(s) => match s.parse::<u32>()? {
            0 => None,
            n => Some(n),
        },
        None => None,
    };

    // 品質：省略なら 80。範囲外はエラー
    // （u8 で読むと 300 などが「数値が大きすぎる」という分かりにくいエラーになるので、u32 で読んでから範囲を確かめる）
    let quality = match args.get(4) {
        Some(s) => s.parse::<u32>()?,
        None => 80,
    };
    if !(1..=100).contains(&quality) {
        return Err("品質は 1〜100 で指定してください".into());
    }
    let quality = quality as u8;

    let settings = Settings {
        format: format_from_path(output).ok_or("対応していない拡張子です")?,
        quality,
        max_size,
    };

    let outcome = compress::compress(input, output, &settings)?;

    if outcome.kept_original {
        eprintln!("元のほうが小さいのでコピーしました");
    }
    let ratio = if outcome.before > 0 {
        100.0 * (outcome.before as f64 - outcome.after as f64) / outcome.before as f64
    } else {
        0.0
    };
    println!(
        "{} → {} バイト, {:.2}% 削減",
        outcome.before, outcome.after, ratio
    );

    Ok(())
}
