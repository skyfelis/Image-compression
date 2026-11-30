//! 引数なしなら GUI、ありなら CLI（仕様は docs/SPEC.md の「CLI」）

// Windows で GUI として起動したとき、後ろにコンソール画面が開かないようにする
#![cfg_attr(windows, windows_subsystem = "windows")]

mod compress;
mod gui;

use compress::{Settings, format_from_path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 1 {
        gui::run()?;
        return Ok(());
    }

    // windows_subsystem = "windows" だと標準出力がどこにもつながらないので、
    // CLI として使うときは起動元のコンソールにつなぎ直す
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }

    if args.len() < 3 {
        eprintln!("使い方: imgc <入力> <出力> [最大サイズ] [品質]");
        eprintln!("  最大サイズ: 長辺の最大ピクセル数。0 または省略でリサイズしない");
        eprintln!("  品質: 1〜100。省略すると 80");
        std::process::exit(1);
    }
    let input = &args[1];
    let output = &args[2];

    let max_size = match args.get(3) {
        Some(s) => match s.parse::<u32>()? {
            0 => None,
            n => Some(n),
        },
        None => None,
    };

    // u8 で読むと 300 などが「数値が大きすぎる」という分かりにくいエラーになるので、u32 で読んでから範囲を確かめる
    let quality = match args.get(4) {
        Some(s) => s.parse::<u32>()?,
        None => 80,
    };
    if !(1..=100).contains(&quality) {
        return Err("品質は 1〜100 で指定してください".into());
    }

    let settings = Settings {
        format: format_from_path(output).ok_or("対応していない拡張子です")?,
        quality: quality as u8,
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
