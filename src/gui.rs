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

/// 一覧の1行分：入力ファイルと、手動リネーム用の出力名
struct FileEntry {
    path: PathBuf,
    name: String,
    size: u64, // 元のファイルサイズ（一覧に表示する）
}

/// 1ファイル分の圧縮結果（画面に表示するための情報）
/// スレッドから送るので、エラーは文字列にしておく（Box<dyn Error> はスレッド間で送れないため）
struct FileResult {
    input_name: String,
    output_name: String,
    outcome: Result<compress::Outcome, String>,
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
    results: Vec<FileResult>,
    error_message: Option<String>, // 圧縮を始める前のエラー（フォルダが作れない など）
    total_jobs: usize,             // 今回圧縮するファイルの数（進み具合の表示に使う）
    receiver: Option<mpsc::Receiver<FileResult>>,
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
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            self.files.push(FileEntry { path, name, size });
        }
    }

    /// 一覧の全ファイルを圧縮して、結果を self.results に入れる
    fn run_compress(&mut self, ctx: &egui::Context) {
        self.results.clear();
        self.error_message = None;
        // 保存先（選んだフォルダの compressed/。選んだのが compressed/ ならそこ）
        let out_dir = save_dir(self.output_dir.as_ref().unwrap());

        // フォルダがなければ作る。作れなかったら、エラーを表示して中止する
        if let Err(e) = std::fs::create_dir_all(&out_dir) {
            self.error_message = Some(format!("出力フォルダを作れませんでした: {}", e));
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
            let resize_to =
                settings
                    .max_size
                    .filter(|&max| match image::image_dimensions(&input.path) {
                        Ok((w, h)) => w > max || h > max,
                        Err(_) => false,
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
        self.total_jobs = jobs.len();

        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);

        thread::spawn(move || {
            for (input, output) in &jobs {
                let result = compress_one(input, output, &settings);
                tx.send(result).ok();
                ctx.request_repaint();
            }
        });
    }

    /// 「入力ファイル」の枠：選択・クリアのボタンと、ファイル一覧
    fn ui_files(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());

            // 見出しの行：左に「入力ファイル（件数）」、右端にボタン
            ui.horizontal(|ui| {
                ui.strong(format!("入力ファイル（{}）", self.files.len()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!busy, egui::Button::new("クリア")).clicked() {
                        self.files.clear();
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("ファイルを選択"))
                        .clicked()
                    {
                        self.dialog.pick_multiple();
                    }
                });
            });

            if self.files.is_empty() {
                ui.weak(&self.message);
                return;
            }

            // ファイルが多くても枠からはみ出さないよう、スクロールできるようにする
            let ext = self.format.extension();
            let naming = self.naming;
            let mut remove: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("files")
                .max_height(160.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, f) in self.files.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            // 「×」で一覧から外す（ループ中は消せないので、番号だけ覚えておく）
                            let x = ui
                                .add_enabled(!busy, egui::Button::new("×").small())
                                .on_hover_text("一覧から外す");
                            if x.clicked() {
                                remove = Some(i);
                            }

                            // ファイル名（マウスを乗せるとフルパスを表示）とサイズ
                            let file_name =
                                f.path.file_name().unwrap_or_default().to_string_lossy();
                            ui.label(file_name.as_ref())
                                .on_hover_text(f.path.display().to_string());
                            ui.weak(human_size(f.size));

                            // 手動リネームのときは、出力名の入力欄
                            if naming == Naming::Manual {
                                ui.label("→");
                                ui.add(
                                    egui::TextEdit::singleline(&mut f.name).desired_width(160.0),
                                );
                                ui.label(format!(".{}", ext));
                                if let Some(err) = name_error(&f.name) {
                                    ui.colored_label(ui.visuals().error_fg_color, err);
                                }
                            }
                        });
                    }
                });
            if let Some(i) = remove {
                self.files.remove(i);
            }
        });
    }

    /// 「設定」の枠：ラベルを左にそろえて、表（Grid）の形で並べる
    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("設定");
            egui::Grid::new("settings")
                .num_columns(2)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label("出力形式");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.format, Format::Jpeg, "JPEG");
                        ui.radio_value(&mut self.format, Format::Png, "PNG");
                        ui.radio_value(&mut self.format, Format::Webp, "WebP");
                        ui.radio_value(&mut self.format, Format::Avif, "AVIF");
                    });
                    ui.end_row();

                    ui.label("品質");
                    ui.horizontal(|ui| {
                        let is_png = self.format == Format::Png;
                        ui.add_enabled(!is_png, egui::Slider::new(&mut self.quality, 1..=100));
                        if is_png {
                            ui.weak("PNG は可逆圧縮なので使いません");
                        }
                    });
                    ui.end_row();

                    ui.label("リサイズ");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.resize, "長辺を");
                        ui.add_enabled(
                            self.resize,
                            egui::DragValue::new(&mut self.max_size)
                                .range(1..=8192)
                                .suffix(" px"),
                        );
                        ui.label("以下に縮小する");
                    });
                    ui.end_row();

                    ui.label("ファイル名");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.naming, Naming::Auto, "自動");
                        ui.radio_value(&mut self.naming, Naming::Manual, "手動");
                    });
                    ui.end_row();
                });
        });
    }

    /// 「出力」の枠：出力先の選択と、実際の保存先
    fn ui_output(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("出力");
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("出力先を選択"))
                    .clicked()
                {
                    self.dir_dialog.pick_directory();
                }
                match &self.output_dir {
                    // 実際に保存されるフォルダを表示する
                    Some(d) => {
                        ui.label(format!("保存先: {}", save_dir(d).display()));
                    }
                    None => {
                        ui.weak("(未選択)");
                    }
                }
            });
        });
    }

    /// 「圧縮する」ボタンと、処理中の進み具合
    fn ui_compress(&mut self, ui: &mut egui::Ui, busy: bool) {
        // 押せない理由（押せるなら None）
        let names_ok =
            self.naming == Naming::Auto || self.files.iter().all(|f| name_error(&f.name).is_none());
        let reason = if self.files.is_empty() {
            Some("ファイルを選択してください")
        } else if self.output_dir.is_none() {
            Some("出力先を選択してください")
        } else if !names_ok {
            Some("ファイル名にエラーがあります")
        } else {
            None
        };
        let ready = !busy && reason.is_none();

        let label = if busy {
            "圧縮中…".to_string()
        } else {
            format!("圧縮する（{}ファイル）", self.files.len())
        };
        let button = egui::Button::new(egui::RichText::new(label).size(16.0).strong())
            .min_size(egui::vec2(ui.available_width(), 36.0));
        if ui.add_enabled(ready, button).clicked() {
            self.run_compress(ui.ctx());
        }

        if busy {
            // 進み具合をバーで表示する
            let done = self.results.len();
            let total = self.total_jobs.max(1);
            ui.add(
                egui::ProgressBar::new(done as f32 / total as f32)
                    .text(format!("処理中… {}/{}", done, self.total_jobs))
                    .animate(true),
            );
        } else if let Some(r) = reason {
            ui.weak(r);
        }
    }

    /// 結果の表：成功は緑、エラーは赤。最後に合計
    fn ui_results(&self, ui: &mut egui::Ui) {
        if let Some(e) = &self.error_message {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if self.results.is_empty() {
            return;
        }

        ui.add_space(8.0);
        ui.strong("結果");
        let ok_color = egui::Color32::from_rgb(90, 180, 90);
        let err_color = ui.visuals().error_fg_color;
        let warn_color = ui.visuals().warn_fg_color;

        egui::Grid::new("results")
            .num_columns(4)
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for r in &self.results {
                    match &r.outcome {
                        Ok(o) => {
                            ui.colored_label(ok_color, "●");
                            ui.label(format!("{} → {}", r.input_name, r.output_name));
                            ui.label(format!(
                                "{} → {}",
                                human_size(o.before),
                                human_size(o.after)
                            ));
                            let ratio = reduction(o.before, o.after);
                            let text = if ratio >= 0.0 {
                                format!("{:.0}% 削減", ratio)
                            } else {
                                format!("{:.0}% 増加", -ratio)
                            };
                            if o.kept_original {
                                ui.label(text).on_hover_text(
                                    "元のほうが小さいので、元のファイルをそのまま使いました",
                                );
                            } else if ratio < 0.0 {
                                ui.colored_label(warn_color, text);
                            } else {
                                ui.label(text);
                            }
                        }
                        Err(e) => {
                            ui.colored_label(err_color, "●");
                            ui.label(&r.input_name);
                            ui.colored_label(err_color, format!("エラー: {}", e));
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });

        // 合計（成功したファイルだけ）。処理が全部終わってから表示する
        let busy = self.receiver.is_some();
        let (before, after) = self
            .results
            .iter()
            .filter_map(|r| r.outcome.as_ref().ok())
            .fold((0u64, 0u64), |(b, a), o| (b + o.before, a + o.after));
        if !busy && before > 0 {
            ui.add_space(4.0);
            ui.strong(format!(
                "合計: {} → {}（{:.0}% 削減）",
                human_size(before),
                human_size(after),
                reduction(before, after)
            ));
        }
    }
}

/// eframe::App トレイトを実装すると「アプリ」として動かせる
impl eframe::App for ImageCompressionApp {
    /// 画面を描くたびに呼ばれる（1秒に何十回も呼ばれることがある）
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // 作業員スレッドから結果が届いていたら、全部受け取る
        let mut finished = false;
        if let Some(rx) = &self.receiver {
            loop {
                match rx.try_recv() {
                    Ok(result) => self.results.push(result),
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
            // 結果が増えても見られるよう、画面全体をスクロールできるようにする
            egui::ScrollArea::vertical()
                .id_salt("main")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.heading("画像圧縮ツール");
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

        // 毎フレーム、ダイアログを描いて「もう選ばれた？」と聞く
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

/// 1ファイルを圧縮して、結果を返す（self を使わない）
fn compress_one(input: &Path, output: &Path, settings: &Settings) -> FileResult {
    let result = compress::compress(
        &input.to_string_lossy(),
        &output.to_string_lossy(),
        settings,
    );
    FileResult {
        input_name: input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        output_name: output
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        // Box<dyn Error> はスレッド間で送れないので、文字列にしておく
        outcome: result.map_err(|e| e.to_string()),
    }
}

/// バイト数を読みやすい単位にする（例: 1129593 → "1.1 MB"）
fn human_size(bytes: u64) -> String {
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
fn reduction(before: u64, after: u64) -> f64 {
    if before == 0 {
        return 0.0;
    }
    100.0 * (before as f64 - after as f64) / before as f64
}

/// 埋め込む日本語フォント（Noto Sans JP Regular, SIL Open Font License 1.1）
/// ビルド時にファイルの中身が実行ファイルに取り込まれる。ライセンスは assets/fonts/OFL.txt
const JP_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSansJP-Regular.otf");

/// 日本語フォントを読み込む
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // 実行ファイルに埋め込んだ Noto Sans JP を使う（どの OS・Web でも同じように表示できる）
    fonts.font_data.insert(
        "jp".to_owned(),
        Arc::new(egui::FontData::from_static(JP_FONT)),
    );

    // egui 標準のフォント（英数字・記号）で表せない文字を、Noto Sans JP で表示する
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

    ctx.set_fonts(fonts);
}

/// GUI を起動する（main.rs から呼ぶ）
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 680.0])
            .with_min_inner_size([560.0, 480.0]),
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
                message: "画像をドロップするか、ファイルを選択してください".to_owned(),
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
                error_message: None,
                total_jobs: 0,
                receiver: None,
                naming: Naming::Auto,
            }))
        }),
    )
}
