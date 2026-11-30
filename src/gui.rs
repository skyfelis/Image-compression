use crate::compress::Format;
use eframe::egui;
use egui_file_dialog::FileDialog;
use std::path::PathBuf;
use std::sync::Arc;

/// アプリの状態（画面に表示するデータ）を持つ構造体
struct ImageCompressionApp {
    message: String,
    files: Vec<PathBuf>,
    dialog: FileDialog,
    format: Format,
    quality: u8,
    resize: bool,
    max_size: u32,
}

impl ImageCompressionApp {
    /// まだ一覧にないファイルだけ追加する
    fn add_file(&mut self, path: PathBuf) {
        if !self.files.contains(&path) {
            self.files.push(path);
        }
    }
}

/// eframe::App トレイトを実装すると「アプリ」として動かせる
impl eframe::App for ImageCompressionApp {
    /// 画面を描くたびに呼ばれる（1秒に何十回も呼ばれることがある）
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dropped = ui.ctx().input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            self.add_file(f.path().to_path_buf());
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("画像圧縮ツール");
            // TODO: self.message を ui.label(...) で表示する
            ui.label(&self.message);
            if ui.button("ファイルを選択").clicked() {
                self.dialog.pick_multiple();
            }

            for p in &self.files {
                ui.label(p.display().to_string());
            }

            if ui.button("クリア").clicked() {
                self.files.clear();
            }

            ui.separator();

            ui.horizontal(|ui| {
                ui.label("出力形式:");
                ui.radio_value(&mut self.format, Format::Jpeg, "JPEG");
                // TODO: Png・Webp・Avif の3つも同じように
                ui.radio_value(&mut self.format, Format::Png, "PNG");
                ui.radio_value(&mut self.format, Format::Webp, "WebP");
                ui.radio_value(&mut self.format, Format::Avif, "AVIF");
            });

            // TODO: 品質スライダー（前回の例そのまま）
            ui.add(egui::Slider::new(&mut self.quality, 1..=100).text("品質"));

            ui.horizontal(|ui| {
                // TODO: ui.checkbox(&mut self.resize, "リサイズする");
                // TODO: 最大サイズの DragValue（前回の例そのまま）
                ui.checkbox(&mut self.resize, "リサイズする");
                ui.add(
                    egui::DragValue::new(&mut self.max_size)
                        .range(1..=8192)
                        .suffix(" px"),
                );
            });
        }); // ← CentralPanel の閉じ（40行目）

        // ↓ ここに移動：毎フレーム、ダイアログを描いて「もう選ばれた？」と聞く
        self.dialog.update(ui.ctx());
        if let Some(paths) = self.dialog.take_picked_multiple() {
            for p in paths {
                self.add_file(p);
            }
        }
    }
}

/// 日本語フォントを読み込む
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // OS ごとに日本語フォントがありそうな場所。見つかった最初の1つを使う
    let candidates = [
        "/usr/share/fonts/opentype/ipaexfont-gothic/ipaexg.ttf", // Linux（今の環境）
        "C:\\Windows\\Fonts\\meiryo.ttc",                        // Windows
        "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",       // Mac
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("jp".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            // TODO: fonts.families の Proportional と Monospace の両方に "jp" を追加する
            //       ヒント: fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().push("jp".to_owned());
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .push("jp".to_owned());
            fonts
                .families
                .get_mut(&egui::FontFamily::Monospace)
                .unwrap()
                .push("jp".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

/// GUI を起動する（main.rs から呼ぶ）
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([720.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "imgc",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(ImageCompressionApp {
                message: "画像をドロップしてください".to_owned(),
                files: Vec::new(),
                dialog: FileDialog::new()
                    .add_file_filter_extensions(
                        "画像",
                        vec!["jpg", "jpeg", "png", "webp", "avif", "gif", "bmp", "tiff"],
                    )
                    .default_file_filter("画像"),
                format: Format::Webp,
                quality: 80,
                resize: false,
                max_size: 1920,
            }))
        }),
    )
}
