//! GUI（仕様は docs/SPEC.md の「GUI」）

mod fonts;
mod naming;
mod panels;
mod theme;
mod units;
mod worker;

use crate::compress::Format;
use eframe::egui;
use egui_file_dialog::FileDialog;
use std::path::PathBuf;
use std::sync::mpsc;
use worker::FileResult;

const APP_NAME: &str = "Shibori";
const EMPTY_MESSAGE: &str = "画像をドロップするか、ファイルを選択してください";

#[derive(PartialEq, Clone, Copy)]
enum Naming {
    Auto,
    Manual,
}

/// ファイル一覧の1行
struct FileEntry {
    path: PathBuf,
    /// 手動リネームの出力名（拡張子なし）
    name: String,
    size: u64,
}

struct ImageCompressionApp {
    files: Vec<FileEntry>,
    dialog: FileDialog,
    format: Format,
    quality: u8,
    resize: bool,
    max_size: u32,
    naming: Naming,
    output_dir: Option<PathBuf>,
    dir_dialog: FileDialog,
    results: Vec<FileResult>,
    /// 圧縮を始める前に起きたエラー
    error_message: Option<String>,
    total_jobs: usize,
    /// 処理中だけ Some
    receiver: Option<mpsc::Receiver<FileResult>>,
}

impl ImageCompressionApp {
    fn new() -> Self {
        let mut extensions = vec!["jpg", "jpeg", "png", "webp", "gif", "bmp", "tiff"];
        if cfg!(feature = "avif-input") {
            extensions.push("avif");
        }

        Self {
            files: Vec::new(),
            dialog: FileDialog::new()
                .add_file_filter_extensions("画像", extensions)
                .default_file_filter("画像"),
            format: Format::Webp,
            quality: 80,
            resize: false,
            max_size: 1920,
            naming: Naming::Auto,
            output_dir: None,
            dir_dialog: FileDialog::new(),
            results: Vec::new(),
            error_message: None,
            total_jobs: 0,
            receiver: None,
        }
    }

    fn add_file(&mut self, path: PathBuf) {
        if self.files.iter().any(|f| f.path == path) {
            return;
        }
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        self.files.push(FileEntry { path, name, size });
    }
}

impl eframe::App for ImageCompressionApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_results();
        let busy = self.is_busy();

        let dropped = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if !busy {
            for f in dropped {
                self.add_file(f.path().to_path_buf());
            }
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("main")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading(egui::RichText::new(APP_NAME).color(theme::BLUE).strong());
                        ui.weak("画像圧縮ツール");
                    });
                    ui.add_space(4.0);
                    self.ui_files(ui, busy);
                    ui.add_space(6.0);
                    self.ui_settings(ui);
                    ui.add_space(6.0);
                    self.ui_output(ui, busy);
                    ui.add_space(10.0);
                    self.ui_compress(ui, busy);
                    self.ui_results(ui);
                });
        });

        // ダイアログは開いている間ずっと描く必要があるので、毎フレーム update して結果を聞きに行く
        self.dialog.update(ui.ctx());
        if let Some(paths) = self.dialog.take_picked_multiple() {
            for p in paths {
                self.add_file(p);
            }
        }
        self.dir_dialog.update(ui.ctx());
        if let Some(dir) = self.dir_dialog.take_picked() {
            self.output_dir = Some(dir);
        }
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 680.0])
            .with_min_inner_size([560.0, 480.0])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon/shibori.png"))
                    .expect("埋め込んだアイコンは正しい PNG のはず"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            fonts::setup(&cc.egui_ctx);
            theme::setup(&cc.egui_ctx);
            Ok(Box::new(ImageCompressionApp::new()))
        }),
    )
}
