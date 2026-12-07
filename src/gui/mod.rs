mod chrome;
mod commit_panel;
mod diff_pane;
mod git_ops;
mod report_modal;
mod staging_pane;
mod state;
mod theme;
mod workers;

use eframe::egui;
use lazycommit::{detect_git_author, diff_view};
use state::{
    SavedSession, WorkerResult, WorkspaceAction, WorkspaceTab, load_saved_session,
    save_session_to_disk,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
};
use theme::{UiPalette, build_visuals};

pub struct LazyCommitApp {
    pub(self) tabs: Vec<WorkspaceTab>,
    pub(self) active_tab: Option<u64>,
    pub(self) next_tab_id: u64,
    pub(self) tx: Sender<WorkerResult>,
    pub(self) rx: Receiver<WorkerResult>,

    // Daily report modal state
    pub(self) show_report: bool,
    pub(self) report_use_tabs: bool,
    pub(self) report_folder: Option<PathBuf>,
    pub(self) report_since: String,
    pub(self) report_author: String,
    pub(self) report_all_authors: bool,
    pub(self) report_output: String,
    pub(self) report_status: String,
    pub(self) report_busy: bool,
    pub(self) report_copied: bool,
    pub light_mode: bool,
    pub wrap_lines: bool,
}

impl Default for LazyCommitApp {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            tx,
            rx,

            show_report: false,
            report_use_tabs: true,
            report_folder: None,
            report_since: "midnight".into(),
            report_author: detect_git_author(None).unwrap_or_default(),
            report_all_authors: false,
            report_output: String::new(),
            report_status: "Ready".into(),
            report_busy: false,
            report_copied: false,
            light_mode: false,
            wrap_lines: true,
        }
    }
}

impl LazyCommitApp {
    pub fn with_project(project: Option<PathBuf>) -> Self {
        let mut app = Self::default();
        let saved = load_saved_session();

        if let Some(ref session) = saved {
            if let Some(light) = session.light_mode {
                app.light_mode = light;
            }
            if let Some(wrap) = session.wrap_lines {
                app.wrap_lines = wrap;
            }

            for p in &session.open_projects {
                if p.is_dir() {
                    app.open_project_internal(p.clone(), false);
                }
            }

            if let Some(ref active) = session.active_project {
                let canonical_active = active.canonicalize().unwrap_or_else(|_| active.clone());
                if let Some(tab) = app
                    .tabs
                    .iter()
                    .find(|t| t.project == *active || t.project == canonical_active)
                {
                    app.active_tab = Some(tab.id);
                }
            }
            if app.active_tab.is_none() {
                app.active_tab = app.tabs.last().map(|t| t.id);
            }
        }

        if let Some(project) = project {
            app.open_project(project);
        }

        app.save_session();
        app
    }

    fn save_session(&self) {
        let open_projects: Vec<PathBuf> = self.tabs.iter().map(|t| t.project.clone()).collect();
        let active_project = self.active_tab.and_then(|id| {
            self.tabs
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.project.clone())
        });
        let session = SavedSession {
            open_projects,
            active_project,
            light_mode: Some(self.light_mode),
            wrap_lines: Some(self.wrap_lines),
        };
        save_session_to_disk(&session);
    }

    fn open_project(&mut self, project: PathBuf) {
        self.open_project_internal(project, true);
    }

    fn open_project_internal(&mut self, project: PathBuf, save: bool) {
        let canonical = project.canonicalize().unwrap_or_else(|_| project.clone());
        if let Some(existing) = self
            .tabs
            .iter()
            .find(|t| t.project == project || t.project == canonical)
        {
            self.active_tab = Some(existing.id);
            if save {
                self.save_session();
            }
            return;
        }

        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(WorkspaceTab {
            id,
            project: canonical,
            state: None,
            selected_file: None,
            cached_diff: None,
            message: String::new(),
            status: "Loading changes…".into(),
            busy: false,
            collapsed_files: HashSet::new(),
        });
        self.active_tab = Some(id);
        self.refresh_tab(id);
        if save {
            self.save_session();
        }
    }

    fn close_tab(&mut self, id: u64) {
        self.tabs.retain(|tab| tab.id != id);
        if self.active_tab == Some(id) {
            self.active_tab = self.tabs.last().map(|tab| tab.id);
        }
        self.save_session();
    }

    fn handle_actions(&mut self, active_id: Option<u64>, actions: Vec<WorkspaceAction>) {
        for action in actions {
            match action {
                WorkspaceAction::OpenProject(path) => self.open_project(path),
                WorkspaceAction::ActivateTab(id) => {
                    if self.active_tab != Some(id) {
                        self.active_tab = Some(id);
                        self.save_session();
                    }
                }
                WorkspaceAction::CloseTab(id) => self.close_tab(id),
                WorkspaceAction::RefreshTab(id) => self.refresh_tab(id),
                WorkspaceAction::ToggleTheme => {
                    self.light_mode = !self.light_mode;
                    self.save_session();
                }
                WorkspaceAction::ToggleWrapLines => {
                    self.wrap_lines = !self.wrap_lines;
                    self.save_session();
                }
                WorkspaceAction::OpenReportModal => {
                    self.show_report = true;
                }
                WorkspaceAction::StageFile(path) => {
                    if let Some(id) = active_id {
                        self.stage_file(id, path);
                    }
                }
                WorkspaceAction::UnstageFile(path) => {
                    if let Some(id) = active_id {
                        self.unstage_file(id, path);
                    }
                }
                WorkspaceAction::DiscardFile { path, is_untracked } => {
                    if let Some(id) = active_id {
                        self.discard_file(id, path, is_untracked);
                    }
                }
                WorkspaceAction::StageAll => {
                    if let Some(id) = active_id {
                        self.stage_all(id);
                    }
                }
                WorkspaceAction::UnstageAll => {
                    if let Some(id) = active_id {
                        self.unstage_all(id);
                    }
                }
                WorkspaceAction::DiscardAllWorking => {
                    if let Some(id) = active_id {
                        self.discard_all_working(id);
                    }
                }
                WorkspaceAction::DeleteAllUntracked => {
                    if let Some(id) = active_id {
                        self.delete_all_untracked(id);
                    }
                }
                WorkspaceAction::StageHunk(patch) => {
                    if let Some(id) = active_id {
                        self.stage_hunk(id, patch);
                    }
                }
                WorkspaceAction::UnstageHunk(patch) => {
                    if let Some(id) = active_id {
                        self.unstage_hunk(id, patch);
                    }
                }
                WorkspaceAction::DiscardHunk(patch) => {
                    if let Some(id) = active_id {
                        self.discard_hunk(id, patch);
                    }
                }
                WorkspaceAction::StageAllAndGenerate => {
                    if let Some(id) = active_id {
                        self.stage_all_and_generate(id);
                    }
                }
                WorkspaceAction::GenerateMessage => {
                    if let Some(id) = active_id {
                        self.generate(id);
                    }
                }
                WorkspaceAction::Commit => {
                    if let Some(id) = active_id {
                        self.commit(id);
                    }
                }
                WorkspaceAction::Push => {
                    if let Some(id) = active_id {
                        self.push_tab(id);
                    }
                }
            }
        }
    }
}

impl eframe::App for LazyCommitApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.poll();
        ctx.request_repaint_after(std::time::Duration::from_millis(100));

        let visuals = build_visuals(self.light_mode);
        let egui_theme = if self.light_mode {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        };
        ctx.set_theme(egui_theme);
        ctx.set_visuals_of(egui_theme, visuals.clone());
        root_ui.style_mut().visuals = visuals;

        let palette = UiPalette::for_mode(self.light_mode);
        let theme = if self.light_mode {
            diff_view::DiffTheme::light()
        } else {
            diff_view::DiffTheme::dark()
        };

        let mut actions = Vec::new();
        let active_id = self.active_tab;

        let available_size = root_ui.available_size();
        egui::Frame::central_panel(root_ui.style()).show(root_ui, |ui| {
            ui.set_min_size(available_size - egui::Vec2::splat(12.0));
            ui.vertical(|ui| {
                let active_busy = active_id
                    .and_then(|id| self.tabs.iter().find(|tab| tab.id == id))
                    .is_some_and(|tab| tab.busy);

                chrome::render_top_navbar(
                    ui,
                    &palette,
                    self.light_mode,
                    active_id.is_some(),
                    active_id,
                    active_busy,
                    &mut actions,
                );
                ui.add_space(6.0);

                chrome::render_workspace_tabs(
                    ui,
                    &palette,
                    &self.tabs,
                    active_id,
                    &mut actions,
                );

                let Some(active_id) = active_id else {
                    chrome::render_empty_state(ui, &palette, &mut actions);
                    return;
                };

                let Some(tab_index) = self.tabs.iter().position(|tab| tab.id == active_id) else {
                    return;
                };

                let wrap_lines = self.wrap_lines;
                let tab = &mut self.tabs[tab_index];
                let staged = tab.state.as_ref().map(|s| s.staged.as_slice()).unwrap_or(&[]);
                let unstaged = tab
                    .state
                    .as_ref()
                    .map(|s| s.unstaged.as_slice())
                    .unwrap_or(&[]);
                let untracked = tab
                    .state
                    .as_ref()
                    .map(|s| s.untracked.as_slice())
                    .unwrap_or(&[]);
                let branch_name = tab
                    .state
                    .as_ref()
                    .map(|s| s.branch.as_str())
                    .unwrap_or("HEAD");
                let ahead_count = tab.state.as_ref().map(|s| s.ahead_count).unwrap_or(0);

                chrome::render_summary_bar(
                    ui,
                    &palette,
                    &tab.project,
                    branch_name,
                    staged.len(),
                    unstaged.len(),
                    untracked.len(),
                    ahead_count,
                    tab.busy,
                    &mut actions,
                );
                ui.add_space(6.0);

                let available_height = ui.available_height();
                let commit_area_height = 160.0;
                let preview_height = (available_height - commit_area_height - 35.0).max(180.0);

                ui.horizontal(|ui| {
                    staging_pane::render_staging_pane(
                        ui,
                        &palette,
                        &theme,
                        active_id,
                        preview_height,
                        staged,
                        unstaged,
                        untracked,
                        &mut tab.selected_file,
                        &mut actions,
                    );

                    diff_pane::render_diff_pane(
                        ui,
                        &palette,
                        &theme,
                        active_id,
                        &tab.project,
                        tab.state.as_ref(),
                        staged,
                        unstaged,
                        untracked,
                        preview_height,
                        wrap_lines,
                        &mut tab.selected_file,
                        &mut tab.cached_diff,
                        &mut tab.collapsed_files,
                        &mut actions,
                    );
                });

                ui.add_space(6.0);

                commit_panel::render_commit_panel(
                    ui,
                    &palette,
                    !staged.is_empty(),
                    !unstaged.is_empty() || !untracked.is_empty(),
                    ahead_count,
                    tab.busy,
                    &mut tab.message,
                    &mut actions,
                );

                chrome::render_status_bar(ui, &palette, &tab.status, tab.busy);
            });
        });

        self.handle_actions(active_id, actions);
        report_modal::render_report_modal(self, &ctx, &palette);
    }
}

pub fn run(initial_project: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1140.0, 780.0])
            .with_min_inner_size([800.0, 560.0])
            .with_title("lazycommit"),
        ..Default::default()
    };
    eframe::run_native(
        "lazycommit",
        options,
        Box::new(move |_cc| Ok(Box::new(LazyCommitApp::with_project(initial_project)))),
    )
}
