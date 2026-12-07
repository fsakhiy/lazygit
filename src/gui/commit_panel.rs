use super::{state::WorkspaceAction, theme::UiPalette};
use eframe::egui;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_commit_panel(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    has_staged: bool,
    has_unstaged_or_untracked: bool,
    ahead_count: usize,
    busy: bool,
    message: &mut String,
    actions: &mut Vec<WorkspaceAction>,
) {
    egui::Frame::new()
        .fill(palette.card_bg)
        .stroke(egui::Stroke::new(1.0, palette.card_border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Commit Message")
                        .strong()
                        .color(palette.heading_text),
                );

                let first_line_len = message.lines().next().map(|l| l.chars().count()).unwrap_or(0);
                let count_color = if first_line_len == 0 {
                    palette.char_count_empty
                } else if first_line_len <= 72 {
                    palette.char_count_ok
                } else {
                    palette.char_count_warn
                };

                ui.label(
                    egui::RichText::new(format!("{first_line_len}/72 chars"))
                        .size(11.0)
                        .color(count_color),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_commit = !busy && has_staged && !message.trim().is_empty();
                    let commit_btn = egui::Button::new(
                        egui::RichText::new("✓ Commit Staged")
                            .strong()
                            .color(if can_commit {
                                palette.commit_btn_text
                            } else {
                                palette.commit_btn_disabled_text
                            }),
                    )
                    .fill(if can_commit {
                        palette.commit_btn_bg
                    } else {
                        palette.commit_btn_disabled_bg
                    });

                    let mut commit_resp = ui.add_enabled(can_commit, commit_btn);
                    if !has_staged {
                        commit_resp = commit_resp.on_hover_text(
                            "Stage files first with '+' to include them in the commit",
                        );
                    }
                    if commit_resp.clicked() {
                        actions.push(WorkspaceAction::Commit);
                    }

                    if ahead_count > 0 {
                        let push_btn = egui::Button::new(
                            egui::RichText::new(format!("🚀 Push ({ahead_count})"))
                                .strong()
                                .color(palette.push_btn_text),
                        )
                        .fill(palette.push_btn_bg);

                        if ui
                            .add_enabled(!busy, push_btn)
                            .on_hover_text(format!(
                                "Push {ahead_count} unpushed commit(s) to remote (git push)"
                            ))
                            .clicked()
                        {
                            actions.push(WorkspaceAction::Push);
                        }
                    }

                    if !has_staged && has_unstaged_or_untracked {
                        let stage_all_gen_btn = egui::Button::new(
                            egui::RichText::new("⚡ Stage All & Generate")
                                .strong()
                                .color(palette.stage_gen_btn_text),
                        )
                        .fill(palette.stage_gen_btn_bg);

                        if ui
                            .add_enabled(!busy, stage_all_gen_btn)
                            .on_hover_text("Stage all changes into git index and immediately generate AI commit message")
                            .clicked()
                        {
                            actions.push(WorkspaceAction::StageAllAndGenerate);
                        }
                    }

                    let can_generate = !busy && has_staged;
                    let generate_btn = egui::Button::new(
                        egui::RichText::new("✦ Generate from Staged")
                            .strong()
                            .color(if can_generate {
                                palette.gen_btn_text
                            } else {
                                palette.gen_btn_disabled_text
                            }),
                    )
                    .fill(if can_generate {
                        palette.gen_btn_bg
                    } else {
                        palette.gen_btn_disabled_bg
                    });

                    let mut gen_resp = ui.add_enabled(can_generate, generate_btn);
                    if !has_staged {
                        gen_resp = gen_resp.on_hover_text(
                            "Stage files using '+' to generate a Conventional Commit message for them",
                        );
                    }
                    if gen_resp.clicked() {
                        actions.push(WorkspaceAction::GenerateMessage);
                    }
                });
            });

            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(message)
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Click '✦ Generate from Staged' or type your Conventional Commit message here (e.g. feat: add authentication)…"),
            );
        });
}
