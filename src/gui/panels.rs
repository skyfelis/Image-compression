//! 画面の各パーツ（見た目は docs/SPEC.md の「画面の構成」「結果の表示」）

use super::naming::{name_error, save_dir};
use super::theme::{self, card, section_title};
use super::units::{human_size, reduction};
use super::{ImageCompressionApp, Naming};
use crate::compress::Format;
use eframe::egui;

impl ImageCompressionApp {
    pub(super) fn ui_files(&mut self, ui: &mut egui::Ui, busy: bool) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                section_title(ui, format!("入力ファイル ({})", self.files.len()));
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
                ui.weak(super::EMPTY_MESSAGE);
                return;
            }

            // ScrollArea の中では self.files を借りているので、self の他のフィールドは先に取り出す
            let ext = self.format.extension();
            let naming = self.naming;
            // ループ中は Vec から消せないので、消す番号だけ覚えておく
            let mut remove: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("files")
                .max_height(160.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, f) in self.files.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!busy, egui::Button::new("×").small())
                                .on_hover_text("一覧から外す")
                                .clicked()
                            {
                                remove = Some(i);
                            }

                            let file_name =
                                f.path.file_name().unwrap_or_default().to_string_lossy();
                            ui.label(file_name.as_ref())
                                .on_hover_text(f.path.display().to_string());
                            ui.weak(human_size(f.size));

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

    pub(super) fn ui_settings(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            section_title(ui, "設定");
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

    pub(super) fn ui_output(&mut self, ui: &mut egui::Ui, busy: bool) {
        card(ui, |ui| {
            section_title(ui, "出力");
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("出力先を選択"))
                    .clicked()
                {
                    self.dir_dialog.pick_directory();
                }
                match &self.output_dir {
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

    pub(super) fn ui_compress(&mut self, ui: &mut egui::Ui, busy: bool) {
        let reason = self.not_ready_reason();
        let ready = !busy && reason.is_none();

        let label = if busy {
            "圧縮中…".to_string()
        } else {
            format!("圧縮する ({}ファイル)", self.files.len())
        };
        // ボタンの中の文字は周りのレイアウトの揃え方に従うので、中央揃えの中に置く
        let clicked = ui
            .with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                let width = ui.available_width();
                ui.add_enabled(ready, theme::primary_button(label, width))
                    .clicked()
            })
            .inner;
        if clicked {
            self.start_compress(ui.ctx());
        }

        if busy {
            let done = self.results.len();
            // 0 で割らないように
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

    /// 圧縮ボタンを押せない理由。押せるなら None
    fn not_ready_reason(&self) -> Option<&'static str> {
        let names_ok =
            self.naming == Naming::Auto || self.files.iter().all(|f| name_error(&f.name).is_none());
        if self.files.is_empty() {
            Some("ファイルを選択してください")
        } else if self.output_dir.is_none() {
            Some("出力先を選択してください")
        } else if !names_ok {
            Some("ファイル名にエラーがあります")
        } else {
            None
        }
    }

    pub(super) fn ui_results(&self, ui: &mut egui::Ui) {
        if let Some(e) = &self.error_message {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if self.results.is_empty() {
            return;
        }

        ui.add_space(8.0);
        card(ui, |ui| self.ui_results_table(ui));
    }

    fn ui_results_table(&self, ui: &mut egui::Ui) {
        section_title(ui, "結果");
        let ok_color = theme::SUCCESS;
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

        let (before, after) = self
            .results
            .iter()
            .filter_map(|r| r.outcome.as_ref().ok())
            .fold((0u64, 0u64), |(b, a), o| (b + o.before, a + o.after));
        if !self.is_busy() && before > 0 {
            ui.add_space(4.0);
            ui.strong(format!(
                "合計: {} → {} ({:.0}% 削減)",
                human_size(before),
                human_size(after),
                reduction(before, after)
            ));
        }
    }
}
