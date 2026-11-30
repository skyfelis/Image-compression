//! 出力先フォルダとファイル名の決め方（仕様は docs/SPEC.md の「出力先」「出力ファイル名」）

use std::path::{Path, PathBuf};

/// 手動リネームの名前に問題があればメッセージを返す
pub(super) fn name_error(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        return Some("名前が空です");
    }

    if name.chars().any(|c| {
        c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return Some("使えない文字があります: \\ / : * ? \" < > |");
    }

    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.len() == 4
            && matches!(base.as_bytes()[3], b'1'..=b'9'));
    if reserved {
        return Some("Windows で使えない名前です (CON, NUL, COM1 など)");
    }

    None
}

/// 選んだフォルダから、実際に保存するフォルダを決める
pub(super) fn save_dir(selected: &Path) -> PathBuf {
    let is_compressed = selected
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("compressed"))
        .unwrap_or(false);
    if is_compressed {
        selected.to_path_buf()
    } else {
        selected.join("compressed")
    }
}

/// 自動リネームのファイル名（拡張子なし）。縮小しないなら resize_to は None
pub(super) fn auto_name(stem: &str, resize_to: Option<u32>) -> String {
    match resize_to {
        Some(size) => format!("{}_{}px", stem, size),
        None => stem.to_string(),
    }
}

/// 名前がぶつからない出力パスを決める
///
/// `taken` は同じ実行で先に決まったパス。まだ保存されていないので `exists()` では気づけない。
pub(super) fn unique_path(dir: &Path, name: &str, ext: &str, taken: &[PathBuf]) -> PathBuf {
    let mut path = dir.join(format!("{}.{}", name, ext));
    let mut n = 1;
    while path.exists() || taken.contains(&path) {
        path = dir.join(format!("{}_{}.{}", name, n, ext));
        n += 1;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_error_accepts_normal_names() {
        for ok in [
            "photo", "dog", "写真", "a.b", "name.", "con2", "COM0", "LPT10", "console",
        ] {
            assert!(name_error(ok).is_none(), "{ok:?} は OK のはず");
        }
    }

    #[test]
    fn name_error_rejects_bad_names() {
        for bad in [
            "",
            "  ",
            "a/b",
            "a\\b",
            "a:b",
            "a*b",
            "a?b",
            "a\"b",
            "a<b",
            "a>b",
            "a|b",
            "a\nb",
            "CON",
            "con",
            "Nul",
            "COM1",
            "lpt9",
            "CON.backup",
            "CON ",
        ] {
            assert!(name_error(bad).is_some(), "{bad:?} はエラーのはず");
        }
    }

    #[test]
    fn save_dir_cases() {
        assert_eq!(
            save_dir(Path::new("/a/photos")),
            PathBuf::from("/a/photos/compressed")
        );
        assert_eq!(
            save_dir(Path::new("/a/photos/compressed")),
            PathBuf::from("/a/photos/compressed")
        );
        assert_eq!(
            save_dir(Path::new("/a/photos/Compressed")),
            PathBuf::from("/a/photos/Compressed")
        );
        assert_eq!(
            save_dir(Path::new("/a/compressed_old")),
            PathBuf::from("/a/compressed_old/compressed")
        );
    }

    #[test]
    fn auto_name_cases() {
        assert_eq!(auto_name("photo", Some(1920)), "photo_1920px");
        assert_eq!(auto_name("photo", None), "photo");
    }

    #[test]
    fn unique_path_avoids_existing_and_taken() {
        let dir = std::env::temp_dir().join(format!("imgc-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // 何もなければそのまま
        assert_eq!(
            unique_path(&dir, "photo", "webp", &[]),
            dir.join("photo.webp")
        );

        // 同じ実行で先に使われていたら _1
        let taken = vec![dir.join("photo.webp")];
        assert_eq!(
            unique_path(&dir, "photo", "webp", &taken),
            dir.join("photo_1.webp")
        );

        // すでにファイルがあれば _1、それも使われていれば _2
        std::fs::write(dir.join("photo.webp"), b"").unwrap();
        assert_eq!(
            unique_path(&dir, "photo", "webp", &[]),
            dir.join("photo_1.webp")
        );
        let taken = vec![dir.join("photo_1.webp")];
        assert_eq!(
            unique_path(&dir, "photo", "webp", &taken),
            dir.join("photo_2.webp")
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
