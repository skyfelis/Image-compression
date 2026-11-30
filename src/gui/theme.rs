//! 白と青を基調にした見た目

use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub(super) const BLUE: Color32 = Color32::from_rgb(37, 99, 235);
const BLUE_DARK: Color32 = Color32::from_rgb(29, 78, 216);
const BLUE_LIGHT: Color32 = Color32::from_rgb(219, 234, 254);
const BLUE_PALE: Color32 = Color32::from_rgb(239, 246, 255);
const BACKGROUND: Color32 = Color32::from_rgb(241, 245, 249);
const BORDER: Color32 = Color32::from_rgb(203, 213, 225);
const TRACK: Color32 = Color32::from_rgb(226, 232, 240);
const TEXT: Color32 = Color32::from_rgb(30, 41, 59);
pub(super) const SUCCESS: Color32 = Color32::from_rgb(22, 163, 74);

pub(super) fn setup(ctx: &egui::Context) {
    // OS がダークモードでも、常にこの配色にする
    ctx.set_theme(egui::Theme::Light);

    let mut v = egui::Visuals::light();
    let radius = CornerRadius::same(6);

    v.panel_fill = BACKGROUND;
    v.window_fill = Color32::WHITE;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = BLUE_PALE;
    v.hyperlink_color = BLUE;
    // プログレスバー・スライダーの塗り・テキストの選択範囲に使われる
    v.selection.bg_fill = BLUE;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.slider_trailing_fill = true;

    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);

    w.inactive.weak_bg_fill = Color32::WHITE;
    // スライダーのレールにも使われるので、白いカードの上で見えるよう白にしない
    w.inactive.bg_fill = TRACK;
    w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);

    w.hovered.weak_bg_fill = BLUE_PALE;
    w.hovered.bg_fill = BLUE_LIGHT;
    w.hovered.bg_stroke = Stroke::new(1.0, BLUE);
    w.hovered.fg_stroke = Stroke::new(1.5, BLUE_DARK);

    w.active.weak_bg_fill = BLUE_LIGHT;
    w.active.bg_fill = BLUE_LIGHT;
    w.active.bg_stroke = Stroke::new(1.0, BLUE_DARK);
    w.active.fg_stroke = Stroke::new(2.0, BLUE_DARK);

    for wv in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        wv.corner_radius = radius;
    }
    v.window_corner_radius = CornerRadius::same(8);

    ctx.set_visuals_of(egui::Theme::Light, v);
}

/// 白いカード（枠）で囲む。`ui.group` は背景を塗らないので、背景色と区別できるよう自前で作る
pub(super) fn card<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::group(ui.style())
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// 見出し（青・本文より大きめ）
///
/// 埋め込んでいるフォントは Regular だけで、`strong()` も色を濃くするだけなので、太さではなく大きさで区別する
pub(super) fn section_title(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).color(BLUE).size(15.5));
}

/// 主要なボタン（青地に白文字）
pub(super) fn primary_button(text: impl Into<String>, width: f32) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text)
            .size(16.0)
            .strong()
            .color(Color32::WHITE),
    )
    .fill(BLUE)
    .min_size(egui::vec2(width, 38.0))
}
