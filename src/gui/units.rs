/// バイト数を KB / MB で表す
pub(super) fn human_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else if b >= 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

/// 削減率（%）。大きくなった場合はマイナス
pub(super) fn reduction(before: u64, after: u64) -> f64 {
    if before == 0 {
        return 0.0;
    }
    100.0 * (before as f64 - after as f64) / before as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_size_units() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(140_462), "137.2 KB");
        assert_eq!(human_size(1_129_593), "1.1 MB");
    }

    #[test]
    fn reduction_rate() {
        assert_eq!(reduction(100, 25), 75.0);
        assert_eq!(reduction(100, 150), -50.0);
        assert_eq!(reduction(100, 100), 0.0);
        assert_eq!(reduction(0, 10), 0.0);
    }
}
