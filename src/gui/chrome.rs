use super::{
    state::{WorkspaceAction, WorkspaceTab},
    theme::UiPalette,
};
use eframe::egui;
use std::path::Path;

pub(super) fn render_top_navbar(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    light_mode: bool,
    has_active_tab: bool,
    active_tab_id: Option<u64>,
    active_busy: bool,
    actions: &mut Vec<WorkspaceAction>,
) {
    egui::Frame::new()
        .fill(palette.card_bg)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .corner_radius(egui::CornerRadius::same(8))
        .stroke(egui::Stroke::new(1.0, palette.card_border))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("⚡ lazycommit")
                        .size(16.0)
                        .strong()
                        .color(palette.title_text),
                );

                egui::Frame::new()
                    .fill(palette.badge_bg)
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .corner_radius(egui::CornerRadius::same(4))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                .size(10.0)
                                .color(palette.badge_text),
                        );
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                if ui
                    .button(egui::RichText::new("📁 Open Repository").strong())
                    .on_hover_text("Open a Git repository as a workspace tab")
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                {
                    actions.push(WorkspaceAction::OpenProject(path));
                }

                let report_btn = egui::Button::new(
                    egui::RichText::new("📋 Daily EOD Report")
                        .strong()
                        .color(palette.secondary_btn_text),
                )
                .fill(palette.secondary_btn_bg)
                .stroke(egui::Stroke::new(1.0, palette.secondary_btn_border));

                if ui
                    .add(report_btn)
                    .on_hover_text(
                        "Generate daily report of committed changes across your repositories",
                    )
                    .clicked()
                {
                    actions.push(WorkspaceAction::OpenReportModal);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let refresh_btn = egui::Button::new(if active_busy {
                        "⏳ Refreshing…"
                    } else {
                        "🔄 Refresh"
                    });
                    if ui
                        .add_enabled(!active_busy && has_active_tab, refresh_btn)
                        .clicked()
                        && let Some(id) = active_tab_id
                    {
                        actions.push(WorkspaceAction::RefreshTab(id));
                    }

                    let theme_label = if light_mode { "☀ Light" } else { "🌙 Dark" };
                    if ui
                        .button(theme_label)
                        .on_hover_text("Toggle Light / Dark theme")
                        .clicked()
                    {
                        actions.push(WorkspaceAction::ToggleTheme);
                    }
                });
            });
        });
}

pub(super) fn render_workspace_tabs(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    tabs: &[WorkspaceTab],
    active_tab: Option<u64>,
    actions: &mut Vec<WorkspaceAction>,
) {
    if tabs.is_empty() {
        return;
    }

    egui::Frame::new()
        .fill(palette.strip_bg)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .corner_radius(egui::CornerRadius::same(6))
        .stroke(egui::Stroke::new(1.0, palette.strip_border))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("workspace-tabs")
                .max_height(32.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for tab in tabs {
                            let is_selected = active_tab == Some(tab.id);
                            let title = tab
                                .project
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("project");

                            let total_count = tab
                                .state
                                .as_ref()
                                .map(|s| s.total_changes())
                                .unwrap_or(0);

                            let tab_bg = if is_selected {
                                palette.tab_selected_bg
                            } else {
                                palette.tab_idle_bg
                            };
                            let tab_stroke = if is_selected {
                                egui::Stroke::new(1.0, palette.tab_selected_border)
                            } else {
                                egui::Stroke::new(1.0, palette.tab_idle_border)
                            };

                            egui::Frame::new()
                                .fill(tab_bg)
                                .stroke(tab_stroke)
                                .inner_margin(egui::Margin::symmetric(10, 4))
                                .corner_radius(egui::CornerRadius::same(6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let label_color = if is_selected {
                                            palette.tab_selected_text
                                        } else {
                                            palette.tab_idle_text
                                        };

                                        let tab_click = ui
                                            .label(
                                                egui::RichText::new(format!("📦 {title}"))
                                                    .color(label_color)
                                                    .strong(),
                                            )
                                            .on_hover_text(tab.project.display().to_string());

                                        if tab_click.clicked() {
                                            actions.push(WorkspaceAction::ActivateTab(tab.id));
                                        }

                                        if total_count > 0 {
                                            egui::Frame::new()
                                                .fill(if is_selected {
                                                    palette.tab_selected_count_bg
                                                } else {
                                                    palette.tab_idle_count_bg
                                                })
                                                .inner_margin(egui::Margin::symmetric(5, 1))
                                                .corner_radius(egui::CornerRadius::same(8))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(
                                                            total_count.to_string(),
                                                        )
                                                        .size(10.0)
                                                        .color(if is_selected {
                                                            palette.tab_selected_count_text
                                                        } else {
                                                            palette.tab_idle_count_text
                                                        }),
                                                    );
                                                });
                                        }

                                        ui.add_space(2.0);
                                        if ui
                                            .small_button("×")
                                            .on_hover_text("Close workspace tab")
                                            .clicked()
                                        {
                                            actions.push(WorkspaceAction::CloseTab(tab.id));
                                        }
                                    });
                                });
                        }
                    });
                });
        });
    ui.add_space(6.0);
}

pub(super) fn render_empty_state(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    actions: &mut Vec<WorkspaceAction>,
) {
    ui.vertical_centered(|ui| {
        ui.add_space(70.0);
        egui::Frame::new()
            .fill(palette.card_bg)
            .stroke(egui::Stroke::new(1.0, palette.card_border))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(36, 28))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("⚡").size(32.0));
                ui.add_space(8.0);
                ui.heading(
                    egui::RichText::new("No Git Workspace Open")
                        .size(18.0)
                        .color(palette.title_text),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Open any Git repository to stage files, inspect diffs, and generate Conventional Commits with AI,\n\
                         or use the Daily Report tool to summarize completed work across multiple projects.",
                    )
                    .color(palette.muted_text),
                );
                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    let open_btn = egui::Button::new(
                        egui::RichText::new("＋ Open Repository")
                            .strong()
                            .color(palette.primary_btn_text),
                    )
                    .fill(palette.primary_btn_bg);

                    if ui.add(open_btn).clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        actions.push(WorkspaceAction::OpenProject(path));
                    }

                    let rep_btn = egui::Button::new(
                        egui::RichText::new("📋 Daily EOD Report")
                            .strong()
                            .color(palette.secondary_btn_text),
                    )
                    .fill(palette.secondary_btn_bg)
                    .stroke(egui::Stroke::new(1.0, palette.secondary_btn_border));

                    if ui.add(rep_btn).clicked() {
                        actions.push(WorkspaceAction::OpenReportModal);
                    }
                });
            });
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_summary_bar(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    project: &Path,
    branch_name: &str,
    staged_len: usize,
    unstaged_len: usize,
    untracked_len: usize,
    ahead_count: usize,
    busy: bool,
    actions: &mut Vec<WorkspaceAction>,
) {
    egui::Frame::new()
        .fill(palette.strip_bg)
        .inner_margin(egui::Margin::symmetric(12, 6))
        .corner_radius(egui::CornerRadius::same(6))
        .stroke(egui::Stroke::new(1.0, palette.strip_border))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(project.display().to_string())
                        .monospace()
                        .color(palette.summary_path_text),
                );

                ui.separator();
                ui.label(
                    egui::RichText::new(format!("🌿 {branch_name}"))
                        .color(palette.summary_branch_text)
                        .strong(),
                );

                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "{staged_len} staged · {unstaged_len} unstaged · {untracked_len} untracked"
                    ))
                    .size(11.0)
                    .color(if staged_len > 0 {
                        palette.summary_staged_text
                    } else {
                        palette.summary_idle_text
                    }),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let push_label = if ahead_count > 0 {
                        format!("🚀 Push ({ahead_count})")
                    } else {
                        "🚀 Push".to_string()
                    };

                    let (btn_bg, btn_fg, btn_border) = if ahead_count > 0 {
                        (
                            palette.push_btn_bg,
                            palette.push_btn_text,
                            palette.summary_push_active_border,
                        )
                    } else {
                        (
                            palette.summary_push_idle_bg,
                            palette.summary_push_idle_text,
                            palette.summary_push_idle_border,
                        )
                    };

                    let push_btn = egui::Button::new(
                        egui::RichText::new(push_label)
                            .size(11.5)
                            .strong()
                            .color(btn_fg),
                    )
                    .fill(btn_bg)
                    .stroke(egui::Stroke::new(1.0, btn_border))
                    .corner_radius(egui::CornerRadius::same(4))
                    .min_size(egui::Vec2::new(0.0, 21.0));

                    let tooltip = if ahead_count > 0 {
                        format!("Push {ahead_count} unpushed commit(s) to remote (git push)")
                    } else {
                        "Push current branch commits to remote repository (git push)".to_string()
                    };

                    if ui.add_enabled(!busy, push_btn).on_hover_text(tooltip).clicked() {
                        actions.push(WorkspaceAction::Push);
                    }
                });
            });
        });
}

pub(super) fn render_status_bar(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    status: &str,
    busy: bool,
) {
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(palette.panel_bg)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let status_dot = if busy {
                    egui::RichText::new("🟡").size(10.0)
                } else if status.contains("error")
                    || status.contains("Error")
                    || status.contains("failed")
                {
                    egui::RichText::new("🔴").size(10.0)
                } else {
                    egui::RichText::new("🟢").size(10.0)
                };
                ui.label(status_dot);
                ui.label(
                    egui::RichText::new(status)
                        .size(11.0)
                        .color(palette.status_text),
                );

                if busy {
                    ui.spinner();
                }
            });
        });
}
