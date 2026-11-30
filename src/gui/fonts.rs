use eframe::egui;
use std::sync::Arc;

/// Noto Sans JP Regular（SIL Open Font License 1.1。assets/fonts/OFL.txt）
const JP_FONT: &[u8] = include_bytes!("../../assets/fonts/NotoSansJP-Regular.otf");

/// egui 標準のフォントで表せない文字を、埋め込んだ日本語フォントで表示する
pub(super) fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "jp".to_owned(),
        Arc::new(egui::FontData::from_static(JP_FONT)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .get_mut(&family)
            .unwrap()
            .push("jp".to_owned());
    }
    ctx.set_fonts(fonts);
}
