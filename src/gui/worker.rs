//! 圧縮を別スレッドで実行し、結果を受け取る

use super::naming::{auto_name, save_dir, unique_path};
use super::{ImageCompressionApp, Naming};
use crate::compress::{self, Settings};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;

/// 1ファイル分の圧縮結果
pub(super) struct FileResult {
    pub(super) input_name: String,
    pub(super) output_name: String,
    /// `Box<dyn Error>` はスレッド間で送れないので、エラーは文字列にしておく
    pub(super) outcome: Result<compress::Outcome, String>,
}

impl ImageCompressionApp {
    /// 一覧の全ファイルの圧縮を、別スレッドで始める
    pub(super) fn start_compress(&mut self, ctx: &egui::Context) {
        self.results.clear();
        self.error_message = None;

        let out_dir = save_dir(self.output_dir.as_ref().unwrap());
        if let Err(e) = std::fs::create_dir_all(&out_dir) {
            self.error_message = Some(format!("出力フォルダを作れませんでした: {}", e));
            return;
        }

        let settings = Settings {
            format: self.format,
            quality: self.quality,
            max_size: self.resize.then_some(self.max_size),
        };

        // 出力パスは、スレッドに渡す前にすべて決めておく（手動の名前は self にしかないため）
        let mut jobs: Vec<(PathBuf, PathBuf)> = Vec::new();
        for input in &self.files {
            let name = match self.naming {
                Naming::Auto => {
                    let stem = input.path.file_stem().unwrap().to_string_lossy();
                    // image_dimensions はヘッダーだけ読むので、画像全体を読み込むより速い
                    let resize_to = settings.max_size.filter(|&max| {
                        image::image_dimensions(&input.path)
                            .map(|(w, h)| w > max || h > max)
                            .unwrap_or(false)
                    });
                    auto_name(&stem, resize_to)
                }
                Naming::Manual => input.name.clone(),
            };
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
                tx.send(compress_one(input, output, &settings)).ok();
                ctx.request_repaint();
            }
        });
    }

    /// 届いている結果をすべて受け取る。スレッドが終わっていれば受け取り口を閉じる
    pub(super) fn poll_results(&mut self) {
        let Some(rx) = &self.receiver else {
            return;
        };
        let mut finished = false;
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
        // rx を借りている間は self.receiver を書き換えられないので、ループの外で閉じる
        if finished {
            self.receiver = None;
        }
    }

    pub(super) fn is_busy(&self) -> bool {
        self.receiver.is_some()
    }
}

fn compress_one(input: &Path, output: &Path, settings: &Settings) -> FileResult {
    let result = compress::compress(
        &input.to_string_lossy(),
        &output.to_string_lossy(),
        settings,
    );
    FileResult {
        input_name: file_name(input),
        output_name: file_name(output),
        outcome: result.map_err(|e| e.to_string()),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
