use crate::compress::{self, Format, Settings};
use eframe::egui;
use egui_file_dialog::FileDialog;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
#[derive(PartialEq, Clone, Copy)]
enum Naming {
    Auto,   // 自動
    Manual, // 手動
}

struct FileEntry {
    path: PathBuf,
    name: String,
}

/// アプリの状態（画面に表示するデータ）を持つ構造体
struct ImageCompressionApp {
    message: String,
    files: Vec<FileEntry>,
    dialog: FileDialog,
    format: Format,
    quality: u8,
    resize: bool,
    max_size: u32,
    output_dir: Option<PathBuf>,
    dir_dialog: FileDialog,
    results: Vec<String>,
    receiver: Option<mpsc::Receiver<String>>,
    naming: Naming,
}

impl ImageCompressionApp {
    /// まだ一覧にないファイルだけ追加する
    fn add_file(&mut self, path: PathBuf) {
        // 一覧の中に、パスが同じものが1つでもあれば追加しない
        let exists = self.files.iter().any(|f| f.path == path);
        if !exists {
            // 手動リネームの初期値は、元の名前（拡張子なし）
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            self.files.push(FileEntry { path, name });
        }
    }

    /// 一覧の全ファイルを圧縮して、結果を self.results に入れる
    fn run_compress(&mut self, ctx: &egui::Context) {
        self.results.clear();
        // 保存先（選んだフォルダの compressed/。選んだのが compressed/ ならそこ）
        let out_dir = save_dir(self.output_dir.as_ref().unwrap());

        // フォルダがなければ作る。作れなかったら、エラーを表示して中止する
        if let Err(e) = std::fs::create_dir_all(&out_dir) {
            self.results.push(format!("出力フォルダを作れませんでした: {}", e));
            return;
        }

        let settings = Settings {
            format: self.format,
            quality: self.quality,
            max_size: if self.resize {
                Some(self.max_size)
            } else {
                None
            },
        };

        // (入力パス, 出力パス) の組を、全ファイル分作る
        let mut jobs: Vec<(PathBuf, PathBuf)> = Vec::new();
        for input in &self.files {
            let stem = input.path.file_stem().unwrap().to_string_lossy();
            // 実際に縮小される場合だけ、最大サイズを名前に入れる
            // （image_dimensions はヘッダーだけ読むので速い）
            let resize_to = settings.max_size.filter(|&max| {
                match image::image_dimensions(&input.path) {
                    Ok((w, h)) => w > max || h > max,
                    Err(_) => false,
                }
            });
            let name = match self.naming {
                Naming::Auto => auto_name(&stem, resize_to),
                Naming::Manual => input.name.clone(),
            };
            // 今回ほかのファイルが使う予定の出力パス
            let taken: Vec<PathBuf> = jobs.iter().map(|(_, out)| out.clone()).collect();
            let output = unique_path(&out_dir, &name, settings.format.extension(), &taken);
            jobs.push((input.path.clone(), output));
        }

        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);

        thread::spawn(move || {
            for (input, output) in &jobs {
                let line = compress_one(input, output, &settings);
                tx.send(line).ok();
                ctx.request_repaint();
            }
        });
    }
}

/// eframe::App トレイトを実装すると「アプリ」として動かせる
impl eframe::App for ImageCompressionApp {
    /// 画面を描くたびに呼ばれる（1秒に何十回も呼ばれることがある）
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut finished = false;
        if let Some(rx) = &self.receiver {
            loop {
                match rx.try_recv() {
                    Ok(line) => self.results.push(line),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
        }
        if finished {
            self.receiver = None;
        }
        // 処理中かどうか（処理中は一覧や出力先を変えられないようにする）
        let busy = self.receiver.is_some();

        let dropped = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if !busy {
            for f in dropped {
                self.add_file(f.path().to_path_buf());
            }
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("画像圧縮ツール");
            ui.label(&self.message);
            if ui.add_enabled(!busy, egui::Button::new("ファイルを選択")).clicked() {
                self.dialog.pick_multiple();
            }

            let ext = self.format.extension();
            for p in &mut self.files {
                // ← &mut にする（入力欄で書き換えるため）
                match self.naming {
                    Naming::Auto => {
                        ui.label(p.path.display().to_string());
                    }
                    Naming::Manual => {
                        ui.horizontal(|ui| {
                            ui.label(
                                p.path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            );
                            ui.label("→");
                            ui.text_edit_singleline(&mut p.name); // 1行の入力欄
                            ui.label(format!(".{}", ext));
                            if let Some(err) = name_error(&p.name) {
                                ui.colored_label(egui::Color32::RED, err);
                            }
                        });
                    }
                }
            }

            if ui.add_enabled(!busy, egui::Button::new("クリア")).clicked() {
                self.files.clear();
            }

            ui.separator();

            ui.horizontal(|ui| {
                ui.label("出力形式:");
                ui.radio_value(&mut self.format, Format::Jpeg, "JPEG");
                ui.radio_value(&mut self.format, Format::Png, "PNG");
                ui.radio_value(&mut self.format, Format::Webp, "WebP");
                ui.radio_value(&mut self.format, Format::Avif, "AVIF");
            });

            ui.horizontal(|ui| {
                ui.label("ファイル名:");
                ui.radio_value(&mut self.naming, Naming::Auto, "自動");
                ui.radio_value(&mut self.naming, Naming::Manual, "手動");
            });

            ui.add_enabled(
                self.format != Format::Png,
                egui::Slider::new(&mut self.quality, 1..=100).text("品質"),
            );

            ui.horizontal(|ui| {
                ui.checkbox(&mut self.resize, "リサイズする");
                ui.add_enabled(
                    self.resize,
                    egui::DragValue::new(&mut self.max_size)
                        .range(1..=8192)
                        .suffix(" px"),
                );
            });
            ui.separator();

            ui.horizontal(|ui| {
                if ui.add_enabled(!busy, egui::Button::new("出力先を選択")).clicked() {
                    self.dir_dialog.pick_directory();
                }
                match &self.output_dir {
                    Some(d) => {
                        // 実際に保存されるフォルダを表示する
                        ui.label(format!("保存先: {}", save_dir(d).display()));
                    }
                    None => {
                        ui.label("（未選択）");
                    }
                }
            });

            // 自動なら常に OK。手動なら、全部の名前にエラーがないときだけ OK
            let names_ok = self.naming == Naming::Auto
                || self.files.iter().all(|f| name_error(&f.name).is_none());
            let ready = !busy && !self.files.is_empty() && self.output_dir.is_some() && names_ok;
            if ui.add_enabled(ready, egui::Button::new("圧縮")).clicked() {
                self.run_compress(ui.ctx());
            }

            if busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!(
                        "処理中… {}/{}",
                        self.results.len(),
                        self.files.len()
                    ));
                });
            }

            for r in &self.results {
                ui.label(r);
            }
        }); // ← CentralPanel の閉じ（40行目）

        // ↓ ここに移動：毎フレーム、ダイアログを描いて「もう選ばれた？」と聞く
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

/// 手動リネームの名前をチェックする。問題がなければ None、あればエラーメッセージを返す
fn name_error(name: &str) -> Option<&'static str> {
    // チェック1：空（または空白だけ）
    if name.trim().is_empty() {
        return Some("名前が空です");
    }

    // チェック2：使えない文字が1つでもあるか（改行などの制御文字も含む）
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return Some("使えない文字があります: \\ / : * ? \" < > |");
    }

    // チェック3：Windows の予約名（CON, NUL, COM1 など）
    // 「CON.backup」のように、最初の . より前が予約名でも使えない
    let base = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.len() == 4
            && matches!(base.as_bytes()[3], b'1'..=b'9'));
    if reserved {
        return Some("Windows で使えない名前です（CON, NUL, COM1 など）");
    }

    None
}

/// 選んだフォルダから、実際に保存するフォルダを決める
/// - 選んだフォルダ自体が compressed なら、そこに保存する（compressed/compressed を作らない）
/// - それ以外は、その中の compressed/ に保存する（すでにあればそれを使う）
/// Windows や Mac はフォルダ名の大文字小文字を区別しないので、Compressed なども同じ扱いにする
fn save_dir(selected: &Path) -> PathBuf {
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

/// 自動リネームのファイル名（拡張子なし）を作る
/// resize_to は「実際に縮小するときの最大サイズ」。縮小しないなら None
/// 例: auto_name("photo", Some(1920)) → "photo_1920px"
///     auto_name("photo", None)       → "photo"
fn auto_name(stem: &str, resize_to: Option<u32>) -> String {
    match resize_to {
        Some(size) => format!("{}_{}px", stem, size),
        None => stem.to_string(),
    }
}

/// 出力パスを決める。同じ名前がすでにあれば _1, _2 … を付ける
/// taken は「今回の実行で、ほかのファイルが使うと決まったパス」
/// （まだ保存されていないので exists() では気づけないため、別にチェックする）
fn unique_path(dir: &Path, name: &str, ext: &str, taken: &[PathBuf]) -> PathBuf {
    let mut path = dir.join(format!("{}.{}", name, ext));
    let mut n = 1;
    while path.exists() || taken.contains(&path) {
        path = dir.join(format!("{}_{}.{}", name, n, ext));
        n += 1;
    }
    path
}

/// 1ファイルを圧縮して、結果の文字列を返す（self を使わない）
fn compress_one(input: &Path, output: &Path, settings: &Settings) -> String {
    let result = compress::compress(
        &input.to_string_lossy(),
        &output.to_string_lossy(),
        settings,
    );

    // 表示用：「元の名前 → 出力の名前」
    let name = input.file_name().unwrap().to_string_lossy();
    let out_name = output.file_name().unwrap().to_string_lossy();

    match result {
        Ok(outcome) => {
            let ratio =
                100.0 * (outcome.before as f64 - outcome.after as f64) / outcome.before as f64;
            let note = if outcome.kept_original {
                "（元のほうが小さいので元のファイルを使用）"
            } else {
                ""
            };
            format!(
                "{} → {}: {} → {} バイト ({:.1}% 削減){}",
                name, out_name, outcome.before, outcome.after, ratio, note
            )
        }
        Err(e) => format!("{}: エラー: {}", name, e),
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

            // ダイアログに表示する拡張子。AVIF は読み込めるビルドのときだけ
            let mut extensions = vec!["jpg", "jpeg", "png", "webp", "gif", "bmp", "tiff"];
            if cfg!(feature = "avif-input") {
                extensions.push("avif");
            }

            Ok(Box::new(ImageCompressionApp {
                message: "画像をドロップしてください".to_owned(),
                files: Vec::new(),
                dialog: FileDialog::new()
                    .add_file_filter_extensions("画像", extensions)
                    .default_file_filter("画像"),
                format: Format::Webp,
                quality: 80,
                resize: false,
                max_size: 1920,
                output_dir: None,
                dir_dialog: FileDialog::new(),
                results: Vec::new(),
                receiver: None,
                naming: Naming::Auto,
            }))
        }),
    )
}
