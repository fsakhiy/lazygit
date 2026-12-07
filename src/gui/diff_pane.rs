use super::{
    git_ops::get_diff_for_selection,
    state::{FileItem, ProjectState, SelectedFile, WorkspaceAction},
    theme::UiPalette,
};
use eframe::egui;
use lazycommit::diff_view::{self, DiffAction, DiffFileStatus, DiffTheme};
use std::{collections::HashSet, path::Path};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_diff_pane(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    theme: &DiffTheme,
    active_id: u64,
    project: &Path,
    state: Option<&ProjectState>,
    staged: &[FileItem],
    unstaged: &[FileItem],
    untracked: &[FileItem],
    preview_height: f32,
    wrap_lines: bool,
    selected: &mut Option<SelectedFile>,
    cached_diff: &mut Option<(SelectedFile, String)>,
    collapsed_files: &mut HashSet<String>,
    actions: &mut Vec<WorkspaceAction>,
) {
    egui::Frame::new()
        .fill(theme.bg_color)
        .stroke(egui::Stroke::new(1.0, theme.gutter_border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(preview_height);
            ui.set_max_height(preview_height);

            ui.vertical(|ui| {
                // --- SUBLIME MERGE FILE TABS STRIP ---
                ui.horizontal(|ui| {
                    let tabs_width = (ui.available_width() - 110.0).max(100.0);
                    ui.allocate_ui_with_layout(
                        egui::Vec2::new(tabs_width, 28.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt(("diff-tabs-scroll", active_id))
                                .max_height(28.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let is_summary_active = selected.is_none();
                                        let summary_bg = if is_summary_active {
                                            palette.diff_tab_active_bg
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        };
                                        let summary_color = if is_summary_active {
                                            palette.diff_tab_active_text
                                        } else {
                                            theme.gutter_text_context
                                        };

                                        egui::Frame::new()
                                            .fill(summary_bg)
                                            .corner_radius(egui::CornerRadius::same(4))
                                            .inner_margin(egui::Margin::symmetric(8, 3))
                                            .show(ui, |ui| {
                                                let click = ui.label(
                                                    egui::RichText::new("Summary")
                                                        .size(11.0)
                                                        .strong()
                                                        .color(summary_color),
                                                );
                                                if click.clicked() {
                                                    *selected = None;
                                                }
                                            });

                                        render_file_tabs(
                                            ui,
                                            palette,
                                            theme,
                                            staged,
                                            DiffFileStatus::Modified,
                                            SelectedFile::Staged,
                                            selected,
                                        );
                                        render_file_tabs(
                                            ui,
                                            palette,
                                            theme,
                                            unstaged,
                                            DiffFileStatus::Modified,
                                            SelectedFile::Unstaged,
                                            selected,
                                        );
                                        render_file_tabs(
                                            ui,
                                            palette,
                                            theme,
                                            untracked,
                                            DiffFileStatus::Untracked,
                                            SelectedFile::Untracked,
                                            selected,
                                        );
                                    });
                                });
                        },
                    );

                    let wrap_label = if wrap_lines {
                        "↩ Wrap: ON"
                    } else {
                        "➡ Wrap: OFF"
                    };
                    let wrap_btn = egui::Button::new(
                        egui::RichText::new(wrap_label)
                            .size(11.0)
                            .color(if wrap_lines {
                                palette.wrap_active_text
                            } else {
                                theme.gutter_text_context
                            }),
                    )
                    .fill(if wrap_lines {
                        palette.wrap_active_bg
                    } else {
                        theme.btn_bg
                    })
                    .stroke(egui::Stroke::new(1.0, theme.btn_border))
                    .corner_radius(egui::CornerRadius::same(4))
                    .min_size(egui::Vec2::new(0.0, 22.0));

                    if ui
                        .add(wrap_btn)
                        .on_hover_text("Toggle line wrapping vs horizontal scrolling")
                        .clicked()
                    {
                        actions.push(WorkspaceAction::ToggleWrapLines);
                    }
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                let parsed_files =
                    collect_parsed_files(project, state, selected.as_ref(), cached_diff);

                let mut diff_actions = Vec::new();
                let scroll_area = if wrap_lines {
                    egui::ScrollArea::vertical()
                } else {
                    egui::ScrollArea::both()
                };
                scroll_area
                    .id_salt(("sublime-diff-scroll", active_id))
                    .max_height(preview_height - 50.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            diff_view::render_diff_view(
                                ui,
                                theme,
                                &parsed_files,
                                collapsed_files,
                                wrap_lines,
                                &mut diff_actions,
                            );
                        });
                    });

                for action in diff_actions {
                    match action {
                        DiffAction::StageFile(p) => actions.push(WorkspaceAction::StageFile(p)),
                        DiffAction::UnstageFile(p) => {
                            actions.push(WorkspaceAction::UnstageFile(p))
                        }
                        DiffAction::DiscardFile(p, is_untracked) => {
                            actions.push(WorkspaceAction::DiscardFile {
                                path: p,
                                is_untracked,
                            });
                        }
                        DiffAction::StageHunk(patch) => {
                            actions.push(WorkspaceAction::StageHunk(patch))
                        }
                        DiffAction::UnstageHunk(patch) => {
                            actions.push(WorkspaceAction::UnstageHunk(patch))
                        }
                        DiffAction::DiscardHunk(patch) => {
                            actions.push(WorkspaceAction::DiscardHunk(patch))
                        }
                        DiffAction::ToggleCollapse(p) => {
                            if !collapsed_files.remove(&p) {
                                collapsed_files.insert(p);
                            }
                        }
                    }
                }
            });
        });
}

fn render_file_tabs(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    theme: &DiffTheme,
    files: &[FileItem],
    badge_status: DiffFileStatus,
    make_selection: fn(String) -> SelectedFile,
    selected: &mut Option<SelectedFile>,
) {
    for f in files {
        let candidate = make_selection(f.path.clone());
        let is_active = selected.as_ref() == Some(&candidate);
        let tab_bg = if is_active {
            palette.diff_tab_active_bg
        } else {
            egui::Color32::TRANSPARENT
        };
        egui::Frame::new()
            .fill(tab_bg)
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    diff_view::render_status_badge(ui, badge_status);
                    let base_name = f.path.rsplit('/').next().unwrap_or(&f.path);
                    let label_color = if is_active {
                        palette.diff_tab_active_text
                    } else {
                        theme.gutter_text_context
                    };
                    if ui
                        .label(
                            egui::RichText::new(base_name)
                                .size(11.0)
                                .color(label_color),
                        )
                        .clicked()
                    {
                        *selected = Some(candidate.clone());
                    }
                });
            });
    }
}

fn collect_parsed_files(
    project: &Path,
    state: Option<&ProjectState>,
    selected: Option<&SelectedFile>,
    cached_diff: &mut Option<(SelectedFile, String)>,
) -> Vec<diff_view::DiffFile> {
    match selected {
        Some(sel) => {
            let diff_str = match cached_diff {
                Some((cached_sel, s)) if cached_sel == sel => s.clone(),
                _ => {
                    let s = get_diff_for_selection(project, sel);
                    *cached_diff = Some((sel.clone(), s.clone()));
                    s
                }
            };
            match sel {
                SelectedFile::Staged(p) => diff_view::parse_unified_diff(
                    &diff_str,
                    Some(p.as_str()),
                    true,
                    Some(DiffFileStatus::Modified),
                ),
                SelectedFile::Unstaged(p) => diff_view::parse_unified_diff(
                    &diff_str,
                    Some(p.as_str()),
                    false,
                    Some(DiffFileStatus::Modified),
                ),
                SelectedFile::Untracked(p) => diff_view::parse_unified_diff(
                    &diff_str,
                    Some(p.as_str()),
                    false,
                    Some(DiffFileStatus::Untracked),
                ),
            }
        }
        None => {
            let mut files = Vec::new();
            if let Some(s) = state {
                if !s.staged_diff.is_empty() {
                    files.extend(diff_view::parse_unified_diff(
                        &s.staged_diff,
                        None,
                        true,
                        Some(DiffFileStatus::Modified),
                    ));
                }
                if !s.unstaged_diff.is_empty() {
                    files.extend(diff_view::parse_unified_diff(
                        &s.unstaged_diff,
                        None,
                        false,
                        Some(DiffFileStatus::Modified),
                    ));
                }
                for u in &s.untracked {
                    let diff_str =
                        get_diff_for_selection(project, &SelectedFile::Untracked(u.path.clone()));
                    files.extend(diff_view::parse_unified_diff(
                        &diff_str,
                        Some(&u.path),
                        false,
                        Some(DiffFileStatus::Untracked),
                    ));
                }
            }
            files
        }
    }
}
