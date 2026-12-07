use super::{LazyCommitApp, theme::UiPalette};
use eframe::egui;

pub(super) fn render_report_modal(
    app: &mut LazyCommitApp,
    ctx: &egui::Context,
    palette: &UiPalette,
) {
    if !app.show_report {
        return;
    }

    let mut show_report = app.show_report;
    let mut generate_report_clicked = false;
    let mut preview_report_clicked = false;
    let mut choose_folder_clicked = false;

    egui::Window::new("📋 Daily End-of-Day (EOD) Report")
        .open(&mut show_report)
        .resizable(true)
        .default_size([840.0, 600.0])
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(
                        "Synthesize committed work across your repositories into a concise, technical end-of-day summary.",
                    )
                    .size(12.0)
                    .color(palette.muted_text),
                );

                ui.add_space(8.0);

                egui::Frame::new()
                    .fill(palette.modal_card_bg)
                    .stroke(egui::Stroke::new(1.0, palette.modal_card_border))
                    .corner_radius(egui::CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Target Scope:").strong());
                            let tab_count = app.tabs.len();
                            ui.radio_value(
                                &mut app.report_use_tabs,
                                true,
                                format!("Open Tabs ({tab_count})"),
                            );
                            ui.radio_value(&mut app.report_use_tabs, false, "Scan Folder");

                            if !app.report_use_tabs {
                                if ui.button("📁 Browse…").clicked() {
                                    choose_folder_clicked = true;
                                }
                                if let Some(folder) = &app.report_folder {
                                    let name = folder
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("folder");
                                    ui.label(
                                        egui::RichText::new(name)
                                            .color(palette.link_text)
                                            .strong(),
                                    )
                                    .on_hover_text(folder.display().to_string());
                                } else {
                                    ui.label(
                                        egui::RichText::new("(Current directory)")
                                            .weak()
                                            .size(11.0),
                                    );
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Time Window:");
                            ui.add(
                                egui::TextEdit::singleline(&mut app.report_since)
                                    .desired_width(90.0),
                            );

                            if ui.small_button("Today").on_hover_text("Since midnight").clicked() {
                                app.report_since = "midnight".into();
                            }
                            if ui
                                .small_button("Yesterday")
                                .on_hover_text("Since yesterday")
                                .clicked()
                            {
                                app.report_since = "yesterday".into();
                            }
                            if ui
                                .small_button("3 Days")
                                .on_hover_text("Past 3 days")
                                .clicked()
                            {
                                app.report_since = "3 days ago".into();
                            }

                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(8.0);

                            ui.label("Author:");
                            ui.add_enabled(
                                !app.report_all_authors,
                                egui::TextEdit::singleline(&mut app.report_author)
                                    .desired_width(150.0),
                            );
                            ui.checkbox(&mut app.report_all_authors, "All authors");
                        });
                    });

                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let gen_btn = egui::Button::new(
                        egui::RichText::new("✦ Generate AI Report")
                            .strong()
                            .color(palette.primary_btn_text),
                    )
                    .fill(palette.primary_btn_bg);

                    if ui.add_enabled(!app.report_busy, gen_btn).clicked() {
                        generate_report_clicked = true;
                    }

                    if ui
                        .add_enabled(!app.report_busy, egui::Button::new("Preview Raw Commits"))
                        .on_hover_text("Display raw git commits without calling OpenAI")
                        .clicked()
                    {
                        preview_report_clicked = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let has_content = !app.report_output.trim().is_empty();
                        let copy_btn_text = if app.report_copied {
                            "✓ Copied to Clipboard"
                        } else {
                            "📋 Copy to Clipboard"
                        };
                        let copy_btn = egui::Button::new(
                            egui::RichText::new(copy_btn_text)
                                .strong()
                                .color(if app.report_copied {
                                    palette.copy_btn_copied_text
                                } else {
                                    palette.copy_btn_text
                                }),
                        )
                        .fill(if app.report_copied {
                            palette.copy_btn_copied_bg
                        } else {
                            palette.copy_btn_bg
                        });

                        if ui.add_enabled(has_content, copy_btn).clicked() {
                            ctx.copy_text(app.report_output.clone());
                            app.report_copied = true;
                        }
                    });
                });

                ui.add_space(8.0);

                let scroll_height = (ui.available_height() - 40.0).max(220.0);
                egui::ScrollArea::both()
                    .id_salt("daily-report-output-scroll")
                    .max_height(scroll_height)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut app.report_output)
                                .desired_width(f32::INFINITY)
                                .desired_rows(20)
                                .font(egui::TextStyle::Monospace)
                                .hint_text(
                                    "Click '✦ Generate AI Report' to produce a concise technical report,\n\
                                     or click 'Preview Raw Commits' to see aggregated git logs across repositories.",
                                ),
                        );
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let status_dot = if app.report_busy {
                        egui::RichText::new("🟡").size(10.0)
                    } else if app.report_status.contains("Error")
                        || app.report_status.contains("failed")
                        || app.report_status.contains("No commits")
                    {
                        egui::RichText::new("🟠").size(10.0)
                    } else {
                        egui::RichText::new("🟢").size(10.0)
                    };
                    ui.label(status_dot);
                    ui.label(
                        egui::RichText::new(&app.report_status)
                            .size(11.0)
                            .color(palette.status_text),
                    );
                    if app.report_busy {
                        ui.spinner();
                    }
                });
            });
        });

    if choose_folder_clicked && let Some(folder) = rfd::FileDialog::new().pick_folder() {
        app.report_folder = Some(folder);
    }
    if preview_report_clicked {
        app.fetch_report_activity(false);
    }
    if generate_report_clicked {
        app.fetch_report_activity(true);
    }

    app.show_report = show_report;
}
