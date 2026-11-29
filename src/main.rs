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
        eprintln!("使い方: imgc <入力> <出力> [最大サイズ]"); // eprintln! はエラー出力（stderr）に書く
        std::process::exit(1);
    }
    let input = &args[1];
    let output = &args[2];

    // 文字列 → 数値の変換は CLI 側の仕事
    let max_size = match args.get(3) {
        Some(s) => Some(s.parse::<u32>()?),
        None => None,
    };

    let settings = Settings {
        format: format_from_path(output).ok_or("対応していない拡張子です")?,
        quality: 80,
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
