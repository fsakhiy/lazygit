use super::{
    state::{FileItem, SelectedFile, WorkspaceAction},
    theme::UiPalette,
};
use eframe::egui;
use lazycommit::diff_view::{self, DiffFileStatus, DiffTheme};

#[derive(Clone, Copy)]
enum SectionKind {
    Staged,
    Unstaged,
    Untracked,
}

impl SectionKind {
    fn title(self) -> &'static str {
        match self {
            Self::Staged => "STAGED FILES",
            Self::Unstaged => "WORKING DIRECTORY",
            Self::Untracked => "UNTRACKED FILES",
        }
    }

    fn empty_label(self) -> &'static str {
        match self {
            Self::Staged => "  No staged files",
            Self::Unstaged => "  No unstaged changes",
            Self::Untracked => "  No untracked files",
        }
    }

    fn colors(self, palette: &UiPalette) -> (egui::Color32, egui::Color32, egui::Color32, egui::Color32) {
        match self {
            Self::Staged => (
                palette.section_staged_text,
                palette.section_staged_badge_bg,
                palette.section_staged_badge_text,
                palette.section_staged_row_bg,
            ),
            Self::Unstaged => (
                palette.section_unstaged_text,
                palette.section_unstaged_badge_bg,
                palette.section_unstaged_badge_text,
                palette.section_unstaged_row_bg,
            ),
            Self::Untracked => (
                palette.section_untracked_text,
                palette.section_untracked_badge_bg,
                palette.section_untracked_badge_text,
                palette.section_untracked_row_bg,
            ),
        }
    }

    fn make_selection(self, path: &str) -> SelectedFile {
        match self {
            Self::Staged => SelectedFile::Staged(path.to_owned()),
            Self::Unstaged => SelectedFile::Unstaged(path.to_owned()),
            Self::Untracked => SelectedFile::Untracked(path.to_owned()),
        }
    }

    fn badge_status(self, file_status: &str) -> DiffFileStatus {
        match self {
            Self::Staged => match file_status.chars().next() {
                Some('A') => DiffFileStatus::Added,
                Some('D') => DiffFileStatus::Deleted,
                Some('R') => DiffFileStatus::Renamed,
                _ => DiffFileStatus::Modified,
            },
            Self::Unstaged => match file_status.chars().next() {
                Some('D') => DiffFileStatus::Deleted,
                _ => DiffFileStatus::Modified,
            },
            Self::Untracked => DiffFileStatus::Untracked,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_staging_pane(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    theme: &DiffTheme,
    active_id: u64,
    preview_height: f32,
    staged: &[FileItem],
    unstaged: &[FileItem],
    untracked: &[FileItem],
    selected: &mut Option<SelectedFile>,
    actions: &mut Vec<WorkspaceAction>,
) {
    egui::Frame::new()
        .fill(palette.card_bg)
        .stroke(egui::Stroke::new(1.0, palette.card_border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 10))
        .show(ui, |ui| {
            ui.set_min_width(280.0);
            ui.set_max_width(340.0);
            ui.set_min_height(preview_height);
            ui.set_max_height(preview_height);

            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("staging-files-scroll", active_id))
                    .max_height(preview_height - 10.0)
                    .show(ui, |ui| {
                        render_section(
                            ui,
                            palette,
                            theme,
                            SectionKind::Staged,
                            staged,
                            selected,
                            actions,
                        );

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);

                        render_section(
                            ui,
                            palette,
                            theme,
                            SectionKind::Unstaged,
                            unstaged,
                            selected,
                            actions,
                        );

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);

                        render_section(
                            ui,
                            palette,
                            theme,
                            SectionKind::Untracked,
                            untracked,
                            selected,
                            actions,
                        );
                    });
            });
        });
}

fn render_section(
    ui: &mut egui::Ui,
    palette: &UiPalette,
    theme: &DiffTheme,
    kind: SectionKind,
    files: &[FileItem],
    selected: &mut Option<SelectedFile>,
    actions: &mut Vec<WorkspaceAction>,
) {
    let (title_color, badge_bg, badge_text, active_row_bg) = kind.colors(palette);

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(kind.title())
                .strong()
                .size(11.0)
                .color(title_color),
        );
        egui::Frame::new()
            .fill(badge_bg)
            .inner_margin(egui::Margin::symmetric(5, 1))
            .corner_radius(egui::CornerRadius::same(6))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(files.len().to_string())
                        .size(10.0)
                        .strong()
                        .color(badge_text),
                );
            });

        if !files.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match kind {
                    SectionKind::Staged => {
                        if diff_view::render_sublime_button(
                            ui,
                            theme,
                            "Unstage All",
                            "Unstage all files back to working directory",
                        )
                        .clicked()
                        {
                            actions.push(WorkspaceAction::UnstageAll);
                        }
                    }
                    SectionKind::Unstaged => {
                        if diff_view::render_sublime_button(
                            ui,
                            theme,
                            "Stage All",
                            "Stage all working directory changes",
                        )
                        .clicked()
                        {
                            actions.push(WorkspaceAction::StageAll);
                        }
                        if diff_view::render_sublime_button(
                            ui,
                            theme,
                            "Discard All",
                            "Discard all unstaged working directory changes",
                        )
                        .clicked()
                        {
                            actions.push(WorkspaceAction::DiscardAllWorking);
                        }
                    }
                    SectionKind::Untracked => {
                        if diff_view::render_sublime_button(
                            ui,
                            theme,
                            "Stage All",
                            "Stage all untracked files into git index",
                        )
                        .clicked()
                        {
                            actions.push(WorkspaceAction::StageAll);
                        }
                        if diff_view::render_sublime_button(
                            ui,
                            theme,
                            "Delete All",
                            "Delete all untracked files from disk",
                        )
                        .clicked()
                        {
                            actions.push(WorkspaceAction::DeleteAllUntracked);
                        }
                    }
                }
            });
        }
    });

    ui.add_space(3.0);

    if files.is_empty() {
        ui.label(
            egui::RichText::new(kind.empty_label())
                .size(11.0)
                .color(theme.gutter_text_context),
        );
        return;
    }

    for file in files {
        let candidate = kind.make_selection(&file.path);
        let is_active = selected.as_ref() == Some(&candidate);
        let row_bg = if is_active {
            active_row_bg
        } else {
            egui::Color32::TRANSPARENT
        };

        egui::Frame::new()
            .fill(row_bg)
            .inner_margin(egui::Margin::symmetric(4, 3))
            .corner_radius(egui::CornerRadius::same(4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    diff_view::render_status_badge(ui, kind.badge_status(&file.status));

                    let path_str = &file.path;
                    let (dir_part, base_part) = match path_str.rfind('/') {
                        Some(pos) => (&path_str[..=pos], &path_str[pos + 1..]),
                        None => ("", path_str.as_str()),
                    };

                    if !dir_part.is_empty() {
                        ui.label(
                            egui::RichText::new(dir_part)
                                .size(10.0)
                                .color(theme.file_text_dir),
                        );
                    }
                    let click = ui.label(
                        egui::RichText::new(base_part)
                            .strong()
                            .color(theme.file_text_name),
                    );
                    if click.clicked() {
                        *selected = Some(candidate.clone());
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match kind {
                            SectionKind::Staged => {
                                if ui.small_button("－").on_hover_text("Unstage file").clicked() {
                                    actions.push(WorkspaceAction::UnstageFile(file.path.clone()));
                                }
                            }
                            SectionKind::Unstaged => {
                                if ui.small_button("＋").on_hover_text("Stage file").clicked() {
                                    actions.push(WorkspaceAction::StageFile(file.path.clone()));
                                }
                                if ui
                                    .small_button("✕")
                                    .on_hover_text("Discard changes")
                                    .clicked()
                                {
                                    actions.push(WorkspaceAction::DiscardFile {
                                        path: file.path.clone(),
                                        is_untracked: false,
                                    });
                                }
                            }
                            SectionKind::Untracked => {
                                if ui
                                    .small_button("＋")
                                    .on_hover_text("Stage untracked file")
                                    .clicked()
                                {
                                    actions.push(WorkspaceAction::StageFile(file.path.clone()));
                                }
                                if ui
                                    .small_button("🗑")
                                    .on_hover_text("Delete file from disk")
                                    .clicked()
                                {
                                    actions.push(WorkspaceAction::DiscardFile {
                                        path: file.path.clone(),
                                        is_untracked: true,
                                    });
                                }
                            }
                        }
                    });
                });
            });
    }
}
