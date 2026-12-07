use eframe::egui;
use lazycommit::{
    collect_all_activity, detect_git_author, diff_view, find_git_repos, format_activity_prompt,
    generate_commit_message, generate_daily_report,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum SelectedFile {
    Staged(String),
    Unstaged(String),
    Untracked(String),
}

impl SelectedFile {
    #[allow(dead_code)]
    fn path(&self) -> &str {
        match self {
            SelectedFile::Staged(p) | SelectedFile::Unstaged(p) | SelectedFile::Untracked(p) => p,
        }
    }
}

#[derive(Clone, Debug)]
struct FileItem {
    path: String,
    status: String,
}

#[derive(Clone)]
struct ProjectState {
    staged: Vec<FileItem>,
    unstaged: Vec<FileItem>,
    untracked: Vec<FileItem>,
    staged_diff: String,
    unstaged_diff: String,
    branch: String,
    ahead_count: usize,
}

impl ProjectState {
    fn total_changes(&self) -> usize {
        self.staged.len() + self.unstaged.len() + self.untracked.len()
    }
}

struct WorkspaceTab {
    id: u64,
    project: PathBuf,
    state: Option<ProjectState>,
    selected_file: Option<SelectedFile>,
    cached_diff: Option<(SelectedFile, String)>,
    message: String,
    status: String,
    busy: bool,
    collapsed_files: HashSet<String>,
}

enum WorkerResult {
    Loaded(u64, Result<ProjectState, String>),
    Generated(u64, Result<String, String>),
    Committed(u64, Result<String, String>),
    Pushed(u64, Result<String, String>),
    ActionDone(u64),
    ReportLoaded(Result<String, String>),
    ReportGenerated(Result<String, String>),
}

pub struct LazyCommitApp {
    tabs: Vec<WorkspaceTab>,
    active_tab: Option<u64>,
    next_tab_id: u64,
    tx: Sender<WorkerResult>,
    rx: Receiver<WorkerResult>,

    // Daily report modal state
    show_report: bool,
    report_use_tabs: bool,
    report_folder: Option<PathBuf>,
    report_since: String,
    report_author: String,
    report_all_authors: bool,
    report_output: String,
    report_status: String,
    report_busy: bool,
    report_copied: bool,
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

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct SavedSession {
    #[serde(default)]
    open_projects: Vec<PathBuf>,
    #[serde(default)]
    active_project: Option<PathBuf>,
    #[serde(default)]
    light_mode: Option<bool>,
    #[serde(default)]
    wrap_lines: Option<bool>,
}

fn get_session_file_path() -> Option<PathBuf> {
    if let Ok(config_home) = env::var("XDG_CONFIG_HOME")
        && !config_home.trim().is_empty()
    {
        return Some(
            PathBuf::from(config_home)
                .join("lazycommit")
                .join("session.json"),
        );
    }
    if let Ok(home) = env::var("HOME")
        && !home.trim().is_empty()
    {
        return Some(
            PathBuf::from(home)
                .join(".config")
                .join("lazycommit")
                .join("session.json"),
        );
    }
    #[cfg(windows)]
    if let Ok(appdata) = env::var("APPDATA")
        && !appdata.trim().is_empty()
    {
        return Some(
            PathBuf::from(appdata)
                .join("lazycommit")
                .join("session.json"),
        );
    }
    None
}

fn load_saved_session() -> Option<SavedSession> {
    let path = get_session_file_path()?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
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
        let Some(path) = get_session_file_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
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
        if let Ok(json) = serde_json::to_string_pretty(&session) {
            let _ = fs::write(path, json);
        }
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
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("Could not run git: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn apply_patch(root: &Path, args: &[&str], patch: &str) -> Result<(), String> {
    use std::io::Write;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not run git apply: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(patch.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("git apply error: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Patch failed to apply".to_string()
        } else {
            err
        });
    }
    Ok(())
}

fn load_project(root: &Path) -> Result<ProjectState, String> {
    let inside = git(root, &["rev-parse", "--is-inside-work-tree"])?;
    if inside.trim() != "true" {
        return Err("Choose a directory inside a Git repository.".into());
    }

    let branch = git(root, &["branch", "--show-current"])
        .or_else(|_| git(root, &["rev-parse", "--abbrev-ref", "HEAD"]))
        .unwrap_or_else(|_| "main".to_string())
        .trim()
        .to_string();

    let status = git(root, &["status", "--porcelain=v1", "--untracked-files=all"])?;
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();

    for line in status.lines() {
        if line.len() < 3 {
            continue;
        }
        if line.starts_with("?? ") {
            let path = line[3..].trim().to_string();
            untracked.push(FileItem {
                path,
                status: "?".into(),
            });
        } else if line.len() >= 4 {
            let x = line.chars().next().unwrap_or(' ');
            let y = line.chars().nth(1).unwrap_or(' ');
            let path = line[3..].trim().to_string();

            if x != ' ' && x != '?' {
                staged.push(FileItem {
                    path: path.clone(),
                    status: x.to_string(),
                });
            }
            if y != ' ' && y != '?' {
                unstaged.push(FileItem {
                    path,
                    status: y.to_string(),
                });
            }
        }
    }

    let staged_diff = git(root, &["diff", "--cached", "--"]).unwrap_or_default();
    let unstaged_diff = git(root, &["diff", "--"]).unwrap_or_default();
    let ahead_count = git(root, &["rev-list", "--count", "@{u}..HEAD"])
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0);

    Ok(ProjectState {
        staged,
        unstaged,
        untracked,
        staged_diff,
        unstaged_diff,
        branch: if branch.is_empty() {
            "HEAD".into()
        } else {
            branch
        },
        ahead_count,
    })
}

fn get_diff_for_selection(root: &Path, selection: &SelectedFile) -> String {
    match selection {
        SelectedFile::Staged(path) => {
            let d = git(root, &["diff", "--cached", "--", path]).unwrap_or_default();
            if d.trim().is_empty() {
                git(root, &["diff", "--cached", path]).unwrap_or_default()
            } else {
                d
            }
        }
        SelectedFile::Unstaged(path) => git(root, &["diff", "--", path]).unwrap_or_default(),
        SelectedFile::Untracked(path) => {
            let full_path = root.join(path);
            let output = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["diff", "--no-index", "/dev/null", path])
                .output();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
                if !stdout.is_empty() {
                    return stdout;
                }
            }
            match std::fs::read(&full_path) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(text) => {
                        let count = text.lines().count();
                        let mut res = format!(
                            "diff --git a/{path} b/{path}\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{count} @@\n"
                        );
                        for l in text.lines() {
                            res.push('+');
                            res.push_str(l);
                            res.push('\n');
                        }
                        res
                    }
                    Err(_) => "[Binary file: preview unavailable]".into(),
                },
                Err(e) => format!("[Could not read file: {e}]"),
            }
        }
    }
}

fn generate_message(diff: String) -> Result<String, String> {
    let key = env::var("OPENAI_API_KEY").unwrap_or_default();
    if key.trim().is_empty() {
        return Err("Set OPENAI_API_KEY in your environment before generating.".into());
    }
    if diff.trim().is_empty() {
        return Err("No staged changes to generate a message from. Stage files first.".into());
    }
    let model = env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-6-luna".into());
    let base_url =
        env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
    let temperature = env::var("OPENAI_TEMPERATURE")
        .ok()
        .and_then(|v| v.parse().ok());
    generate_commit_message(&diff, model, &key, &base_url, temperature)
}

impl LazyCommitApp {
    fn refresh_tab(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Refreshing changes…".into();
        thread::spawn(move || {
            let _ = tx.send(WorkerResult::Loaded(id, load_project(&root)));
        });
    }

    fn stage_file(&mut self, id: u64, path: String) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = format!("Staging {path}…");
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["add", "--", &path])
                .output();
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn unstage_file(&mut self, id: u64, path: String) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = format!("Unstaging {path}…");
        tab.cached_diff = None;
        thread::spawn(move || {
            let has_head = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["rev-parse", "--verify", "HEAD"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if has_head {
                let _ = Command::new("git")
                    .arg("-C")
                    .arg(&root)
                    .args(["restore", "--staged", "--", &path])
                    .output();
            } else {
                let _ = Command::new("git")
                    .arg("-C")
                    .arg(&root)
                    .args(["rm", "--cached", "--", &path])
                    .output();
            }
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn stage_all(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Staging all changes…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["add", "-A"])
                .output();
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn unstage_all(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Unstaging all changes…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let has_head = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["rev-parse", "--verify", "HEAD"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if has_head {
                let _ = Command::new("git")
                    .arg("-C")
                    .arg(&root)
                    .args(["restore", "--staged", "."])
                    .output();
            } else {
                let _ = Command::new("git")
                    .arg("-C")
                    .arg(&root)
                    .args(["rm", "-r", "--cached", "."])
                    .output();
            }
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn stage_all_and_generate(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Staging all changes and generating commit message…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["add", "-A"])
                .output();
            let state = load_project(&root);
            let diff = state
                .as_ref()
                .map(|s| s.staged_diff.clone())
                .unwrap_or_default();
            let _ = tx.send(WorkerResult::Loaded(id, state));
            let _ = tx.send(WorkerResult::Generated(id, generate_message(diff)));
        });
    }

    fn stage_hunk(&mut self, id: u64, patch: String) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Staging hunk…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = apply_patch(&root, &["apply", "--cached", "--recount", "-"], &patch);
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn unstage_hunk(&mut self, id: u64, patch: String) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Unstaging hunk…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = apply_patch(
                &root,
                &["apply", "--cached", "--reverse", "--recount", "-"],
                &patch,
            );
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn discard_hunk(&mut self, id: u64, patch: String) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Discarding hunk…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = apply_patch(&root, &["apply", "--reverse", "--recount", "-"], &patch);
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn discard_file(&mut self, id: u64, path: String, is_untracked: bool) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = format!("Discarding {path}…");
        tab.cached_diff = None;
        thread::spawn(move || {
            if is_untracked {
                let full = root.join(&path);
                if full.is_file() {
                    let _ = std::fs::remove_file(full);
                } else if full.is_dir() {
                    let _ = std::fs::remove_dir_all(full);
                }
            } else {
                let _ = Command::new("git")
                    .arg("-C")
                    .arg(&root)
                    .args(["restore", "--", &path])
                    .output();
            }
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn discard_all_working(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Discarding all working tree changes…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["restore", "."])
                .output();
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn delete_all_untracked(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Deleting all untracked files…".into();
        tab.cached_diff = None;
        thread::spawn(move || {
            let _ = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["clean", "-fd"])
                .output();
            let _ = tx.send(WorkerResult::ActionDone(id));
        });
    }

    fn poll(&mut self) {
        while let Ok(result) = self.rx.try_recv() {
            match result {
                WorkerResult::Loaded(id, result) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.busy = false;
                        match result {
                            Ok(state) => {
                                let total = state.total_changes();
                                let staged_count = state.staged.len();
                                tab.status = format!("{total} change(s) ({staged_count} staged)");

                                // Keep selected file if it still exists, otherwise auto-select first available
                                let current_selection_valid =
                                    tab.selected_file.as_ref().is_some_and(|sel| match sel {
                                        SelectedFile::Staged(p) => {
                                            state.staged.iter().any(|f| &f.path == p)
                                        }
                                        SelectedFile::Unstaged(p) => {
                                            state.unstaged.iter().any(|f| &f.path == p)
                                        }
                                        SelectedFile::Untracked(p) => {
                                            state.untracked.iter().any(|f| &f.path == p)
                                        }
                                    });

                                if !current_selection_valid {
                                    tab.selected_file = if let Some(f) = state.staged.first() {
                                        Some(SelectedFile::Staged(f.path.clone()))
                                    } else if let Some(f) = state.unstaged.first() {
                                        Some(SelectedFile::Unstaged(f.path.clone()))
                                    } else if let Some(f) = state.untracked.first() {
                                        Some(SelectedFile::Untracked(f.path.clone()))
                                    } else {
                                        None
                                    };
                                }

                                tab.cached_diff = None;
                                tab.state = Some(state);
                            }
                            Err(error) => tab.status = error,
                        }
                    }
                }
                WorkerResult::ActionDone(id) => {
                    self.refresh_tab(id);
                }
                WorkerResult::Generated(id, result) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.busy = false;
                        match result {
                            Ok(message) => {
                                tab.message = message;
                                tab.status =
                                    "Commit message generated! Review and commit when ready."
                                        .into();
                            }
                            Err(error) => tab.status = error,
                        }
                    }
                }
                WorkerResult::Committed(id, result) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.busy = false;
                        match result {
                            Ok(output) => {
                                tab.status = if output.trim().is_empty() {
                                    "Commit created successfully.".into()
                                } else {
                                    output.trim().to_owned()
                                };
                                tab.message.clear();
                                tab.cached_diff = None;
                                self.refresh_tab(id);
                            }
                            Err(error) => tab.status = error,
                        }
                    }
                }
                WorkerResult::Pushed(id, result) => {
                    if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.busy = false;
                        match result {
                            Ok(output) => {
                                tab.status = if output.trim().is_empty() {
                                    "Pushed commits successfully.".into()
                                } else {
                                    format!("Push successful: {}", output.trim())
                                };
                                self.refresh_tab(id);
                            }
                            Err(error) => tab.status = format!("Push failed: {error}"),
                        }
                    }
                }
                WorkerResult::ReportLoaded(result) => {
                    self.report_busy = false;
                    match result {
                        Ok(text) => {
                            self.report_output = text;
                            self.report_status = "Raw git commits loaded.".into();
                        }
                        Err(err) => {
                            self.report_status = err;
                        }
                    }
                }
                WorkerResult::ReportGenerated(result) => {
                    self.report_busy = false;
                    match result {
                        Ok(report) => {
                            self.report_output = report;
                            self.report_status = "Daily report generated! Ready to copy.".into();
                        }
                        Err(err) => {
                            self.report_status = err;
                        }
                    }
                }
            }
        }
    }

    fn fetch_report_activity(&mut self, call_ai: bool) {
        let repos = if self.report_use_tabs {
            let tab_repos: Vec<PathBuf> = self.tabs.iter().map(|t| t.project.clone()).collect();
            if tab_repos.is_empty() {
                if let Some(folder) = &self.report_folder {
                    find_git_repos(&[folder.clone()])
                } else {
                    find_git_repos(
                        &[std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))],
                    )
                }
            } else {
                tab_repos
            }
        } else if let Some(folder) = &self.report_folder {
            find_git_repos(&[folder.clone()])
        } else {
            find_git_repos(&[std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))])
        };

        if repos.is_empty() {
            self.report_status = "No Git repositories found to report on.".into();
            return;
        }

        let since = self.report_since.clone();
        let author = if self.report_all_authors {
            None
        } else if !self.report_author.trim().is_empty() {
            Some(self.report_author.clone())
        } else {
            None
        };

        let tx = self.tx.clone();
        self.report_busy = true;
        self.report_copied = false;
        self.report_status = if call_ai {
            "Collecting commits and generating AI report…".into()
        } else {
            "Collecting commit history…".into()
        };

        thread::spawn(move || {
            let activities = collect_all_activity(&repos, &since, author.as_deref());
            if activities.is_empty() {
                let msg = format!(
                    "No commits found since '{}' across {} repository(ies).",
                    since,
                    repos.len()
                );
                if call_ai {
                    let _ = tx.send(WorkerResult::ReportGenerated(Err(msg)));
                } else {
                    let _ = tx.send(WorkerResult::ReportLoaded(Ok(msg)));
                }
                return;
            }

            let prompt = format_activity_prompt(&activities, &since);
            if !call_ai {
                let _ = tx.send(WorkerResult::ReportLoaded(Ok(prompt)));
                return;
            }

            let key = env::var("OPENAI_API_KEY").unwrap_or_default();
            if key.trim().is_empty() {
                let _ = tx.send(WorkerResult::ReportGenerated(Err(
                    "Set OPENAI_API_KEY in your environment to generate an AI report, or click 'Preview Commits' for raw logs.".into(),
                )));
                return;
            }
            let model = env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-6-luna".into());
            let base_url =
                env::var("OPENAI_BASE_URL").unwrap_or_else(|_| "https://api.openai.com/v1".into());
            let temperature = env::var("OPENAI_TEMPERATURE")
                .ok()
                .and_then(|v| v.parse().ok());

            let res = generate_daily_report(&prompt, model, &key, &base_url, temperature);
            let _ = tx.send(WorkerResult::ReportGenerated(res));
        });
    }

    fn generate(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let Some(state) = &tab.state else { return };
        if state.staged.is_empty() {
            tab.status = "No files staged. Click '+' on files to stage them first.".into();
            return;
        }
        let diff = state.staged_diff.clone();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Generating commit message for staged changes…".into();
        thread::spawn(move || {
            let _ = tx.send(WorkerResult::Generated(id, generate_message(diff)));
        });
    }

    fn commit(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let Some(state) = tab.state.as_ref() else {
            return;
        };
        let root = tab.project.clone();
        let message = tab.message.trim().to_owned();
        if message.is_empty() {
            tab.status = "Enter or generate a commit message first.".into();
            return;
        }
        if state.staged.is_empty() {
            tab.status = "No files staged to commit. Use '+' to stage changes first.".into();
            return;
        }

        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Executing git commit for staged changes…".into();
        thread::spawn(move || {
            let mut command = Command::new("git");
            command.arg("-C").arg(root).arg("commit");
            command.args(["-m", &message]);
            let output = command
                .output()
                .map_err(|e| format!("Could not run git commit: {e}"))
                .and_then(|out| {
                    if out.status.success() {
                        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
                    } else {
                        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
                    }
                });
            let _ = tx.send(WorkerResult::Committed(id, output));
        });
    }

    fn push_tab(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        let root = tab.project.clone();
        let branch = tab
            .state
            .as_ref()
            .map(|s| s.branch.clone())
            .unwrap_or_default();
        let tx = self.tx.clone();
        tab.busy = true;
        tab.status = "Executing git push…".into();
        thread::spawn(move || {
            let mut command = Command::new("git");
            command.arg("-C").arg(&root).arg("push");
            let output = command.output();

            let result = match output {
                Ok(out) if out.status.success() => {
                    let stdout_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let stderr_str = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let msg = if !stderr_str.is_empty() {
                        stderr_str
                    } else if !stdout_str.is_empty() {
                        stdout_str
                    } else {
                        "Everything up-to-date".into()
                    };
                    Ok(msg)
                }
                Ok(out) => {
                    let stderr_str = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let stdout_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let combined_err = format!("{stderr_str}\n{stdout_str}").trim().to_string();

                    // If failed because no upstream is configured, try `git push -u origin <branch>`
                    if (combined_err.contains("no upstream branch")
                        || combined_err.contains("--set-upstream"))
                        && !branch.is_empty()
                        && branch != "HEAD"
                    {
                        let mut retry_cmd = Command::new("git");
                        retry_cmd
                            .arg("-C")
                            .arg(&root)
                            .args(["push", "-u", "origin", &branch]);
                        if let Ok(retry_out) = retry_cmd.output() {
                            if retry_out.status.success() {
                                let retry_err = String::from_utf8_lossy(&retry_out.stderr)
                                    .trim()
                                    .to_string();
                                let retry_out_str = String::from_utf8_lossy(&retry_out.stdout)
                                    .trim()
                                    .to_string();
                                let msg = if !retry_err.is_empty() {
                                    retry_err
                                } else {
                                    retry_out_str
                                };
                                Ok(format!("Pushed & set upstream origin/{branch}: {msg}"))
                            } else {
                                let err = String::from_utf8_lossy(&retry_out.stderr)
                                    .trim()
                                    .to_string();
                                Err(err)
                            }
                        } else {
                            Err(combined_err)
                        }
                    } else {
                        Err(combined_err)
                    }
                }
                Err(e) => Err(format!("Could not run git push: {e}")),
            };

            let _ = tx.send(WorkerResult::Pushed(id, result));
        });
    }
}

struct UiPalette {
    panel_bg: egui::Color32,
    card_bg: egui::Color32,
    card_border: egui::Color32,
    strip_bg: egui::Color32,
    strip_border: egui::Color32,
    modal_card_bg: egui::Color32,
    modal_card_border: egui::Color32,

    title_text: egui::Color32,
    heading_text: egui::Color32,
    muted_text: egui::Color32,
    status_text: egui::Color32,
    link_text: egui::Color32,

    badge_bg: egui::Color32,
    badge_text: egui::Color32,

    secondary_btn_bg: egui::Color32,
    secondary_btn_text: egui::Color32,
    secondary_btn_border: egui::Color32,

    tab_selected_bg: egui::Color32,
    tab_selected_border: egui::Color32,
    tab_selected_text: egui::Color32,
    tab_selected_count_bg: egui::Color32,
    tab_selected_count_text: egui::Color32,

    tab_idle_bg: egui::Color32,
    tab_idle_border: egui::Color32,
    tab_idle_text: egui::Color32,
    tab_idle_count_bg: egui::Color32,
    tab_idle_count_text: egui::Color32,

    primary_btn_bg: egui::Color32,
    primary_btn_text: egui::Color32,

    char_count_empty: egui::Color32,
    char_count_ok: egui::Color32,
    char_count_warn: egui::Color32,

    commit_btn_bg: egui::Color32,
    commit_btn_text: egui::Color32,
    commit_btn_disabled_bg: egui::Color32,
    commit_btn_disabled_text: egui::Color32,

    push_btn_bg: egui::Color32,
    push_btn_text: egui::Color32,

    stage_gen_btn_bg: egui::Color32,
    stage_gen_btn_text: egui::Color32,

    gen_btn_bg: egui::Color32,
    gen_btn_text: egui::Color32,
    gen_btn_disabled_bg: egui::Color32,
    gen_btn_disabled_text: egui::Color32,

    copy_btn_bg: egui::Color32,
    copy_btn_text: egui::Color32,
    copy_btn_copied_bg: egui::Color32,
    copy_btn_copied_text: egui::Color32,
}

impl UiPalette {
    fn dark() -> Self {
        Self {
            panel_bg: egui::Color32::from_rgb(17, 19, 24),
            card_bg: egui::Color32::from_rgb(22, 25, 33),
            card_border: egui::Color32::from_rgb(38, 44, 58),
            strip_bg: egui::Color32::from_rgb(20, 23, 30),
            strip_border: egui::Color32::from_rgb(34, 39, 52),
            modal_card_bg: egui::Color32::from_rgb(25, 29, 38),
            modal_card_border: egui::Color32::from_rgb(42, 48, 64),

            title_text: egui::Color32::from_rgb(240, 243, 248),
            heading_text: egui::Color32::from_rgb(230, 235, 248),
            muted_text: egui::Color32::from_rgb(145, 155, 175),
            status_text: egui::Color32::from_rgb(170, 180, 200),
            link_text: egui::Color32::from_rgb(130, 180, 230),

            badge_bg: egui::Color32::from_rgb(34, 40, 53),
            badge_text: egui::Color32::from_rgb(140, 150, 170),

            secondary_btn_bg: egui::Color32::from_rgb(32, 54, 88),
            secondary_btn_text: egui::Color32::from_rgb(210, 225, 255),
            secondary_btn_border: egui::Color32::from_rgb(48, 76, 120),

            tab_selected_bg: egui::Color32::from_rgb(38, 46, 62),
            tab_selected_border: egui::Color32::from_rgb(65, 82, 115),
            tab_selected_text: egui::Color32::from_rgb(240, 245, 255),
            tab_selected_count_bg: egui::Color32::from_rgb(52, 65, 92),
            tab_selected_count_text: egui::Color32::from_rgb(175, 190, 215),

            tab_idle_bg: egui::Color32::from_rgb(26, 30, 39),
            tab_idle_border: egui::Color32::from_rgb(36, 42, 54),
            tab_idle_text: egui::Color32::from_rgb(160, 170, 188),
            tab_idle_count_bg: egui::Color32::from_rgb(36, 42, 56),
            tab_idle_count_text: egui::Color32::from_rgb(175, 190, 215),

            primary_btn_bg: egui::Color32::from_rgb(45, 95, 160),
            primary_btn_text: egui::Color32::WHITE,

            char_count_empty: egui::Color32::from_rgb(120, 130, 145),
            char_count_ok: egui::Color32::from_rgb(110, 190, 140),
            char_count_warn: egui::Color32::from_rgb(240, 170, 70),

            commit_btn_bg: egui::Color32::from_rgb(35, 120, 75),
            commit_btn_text: egui::Color32::WHITE,
            commit_btn_disabled_bg: egui::Color32::from_rgb(35, 120, 75),
            commit_btn_disabled_text: egui::Color32::WHITE,

            push_btn_bg: egui::Color32::from_rgb(32, 85, 170),
            push_btn_text: egui::Color32::WHITE,

            stage_gen_btn_bg: egui::Color32::from_rgb(35, 75, 125),
            stage_gen_btn_text: egui::Color32::from_rgb(215, 235, 255),

            gen_btn_bg: egui::Color32::from_rgb(65, 45, 115),
            gen_btn_text: egui::Color32::from_rgb(235, 230, 255),
            gen_btn_disabled_bg: egui::Color32::from_rgb(65, 45, 115),
            gen_btn_disabled_text: egui::Color32::from_rgb(235, 230, 255),

            copy_btn_bg: egui::Color32::from_rgb(38, 46, 62),
            copy_btn_text: egui::Color32::from_rgb(220, 230, 250),
            copy_btn_copied_bg: egui::Color32::from_rgb(25, 60, 40),
            copy_btn_copied_text: egui::Color32::from_rgb(130, 230, 160),
        }
    }

    fn light() -> Self {
        Self {
            panel_bg: egui::Color32::from_rgb(246, 248, 252),
            card_bg: egui::Color32::from_rgb(240, 243, 248),
            card_border: egui::Color32::from_rgb(215, 222, 234),
            strip_bg: egui::Color32::from_rgb(236, 240, 247),
            strip_border: egui::Color32::from_rgb(212, 220, 232),
            modal_card_bg: egui::Color32::from_rgb(240, 243, 248),
            modal_card_border: egui::Color32::from_rgb(215, 222, 234),

            title_text: egui::Color32::from_rgb(24, 30, 44),
            heading_text: egui::Color32::from_rgb(28, 35, 50),
            muted_text: egui::Color32::from_rgb(95, 105, 125),
            status_text: egui::Color32::from_rgb(75, 85, 105),
            link_text: egui::Color32::from_rgb(25, 95, 175),

            badge_bg: egui::Color32::from_rgb(224, 230, 240),
            badge_text: egui::Color32::from_rgb(85, 95, 115),

            secondary_btn_bg: egui::Color32::from_rgb(222, 234, 252),
            secondary_btn_text: egui::Color32::from_rgb(24, 78, 165),
            secondary_btn_border: egui::Color32::from_rgb(185, 208, 242),

            tab_selected_bg: egui::Color32::from_rgb(255, 255, 255),
            tab_selected_border: egui::Color32::from_rgb(135, 170, 225),
            tab_selected_text: egui::Color32::from_rgb(20, 28, 42),
            tab_selected_count_bg: egui::Color32::from_rgb(220, 234, 252),
            tab_selected_count_text: egui::Color32::from_rgb(25, 85, 175),

            tab_idle_bg: egui::Color32::from_rgb(228, 233, 242),
            tab_idle_border: egui::Color32::from_rgb(205, 213, 226),
            tab_idle_text: egui::Color32::from_rgb(80, 90, 110),
            tab_idle_count_bg: egui::Color32::from_rgb(212, 220, 234),
            tab_idle_count_text: egui::Color32::from_rgb(75, 88, 110),

            primary_btn_bg: egui::Color32::from_rgb(30, 105, 210),
            primary_btn_text: egui::Color32::WHITE,

            char_count_empty: egui::Color32::from_rgb(110, 120, 138),
            char_count_ok: egui::Color32::from_rgb(25, 135, 65),
            char_count_warn: egui::Color32::from_rgb(195, 110, 15),

            commit_btn_bg: egui::Color32::from_rgb(32, 142, 78),
            commit_btn_text: egui::Color32::WHITE,
            commit_btn_disabled_bg: egui::Color32::from_rgb(224, 234, 228),
            commit_btn_disabled_text: egui::Color32::from_rgb(125, 145, 133),

            push_btn_bg: egui::Color32::from_rgb(30, 105, 210),
            push_btn_text: egui::Color32::WHITE,

            stage_gen_btn_bg: egui::Color32::from_rgb(30, 105, 200),
            stage_gen_btn_text: egui::Color32::WHITE,

            gen_btn_bg: egui::Color32::from_rgb(95, 65, 185),
            gen_btn_text: egui::Color32::WHITE,
            gen_btn_disabled_bg: egui::Color32::from_rgb(230, 228, 240),
            gen_btn_disabled_text: egui::Color32::from_rgb(135, 130, 160),

            copy_btn_bg: egui::Color32::from_rgb(232, 236, 244),
            copy_btn_text: egui::Color32::from_rgb(35, 45, 65),
            copy_btn_copied_bg: egui::Color32::from_rgb(220, 245, 225),
            copy_btn_copied_text: egui::Color32::from_rgb(25, 125, 55),
        }
    }
}

impl eframe::App for LazyCommitApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.poll();
        ctx.request_repaint_after(std::time::Duration::from_millis(100));

        let visuals = if self.light_mode {
            let mut v = egui::Visuals::light();
            v.panel_fill = egui::Color32::from_rgb(246, 248, 252);
            v.window_fill = egui::Color32::from_rgb(255, 255, 255);
            v.faint_bg_color = egui::Color32::from_rgb(238, 241, 247);
            v.extreme_bg_color = egui::Color32::from_rgb(255, 255, 255);

            v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(240, 243, 248);
            v.widgets.noninteractive.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(215, 222, 234));
            v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);

            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(232, 236, 244);
            v.widgets.inactive.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(205, 212, 225));
            v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(218, 225, 238);
            v.widgets.hovered.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(175, 190, 215));
            v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

            v.widgets.active.bg_fill = egui::Color32::from_rgb(205, 215, 232);
            v.widgets.active.corner_radius = egui::CornerRadius::same(6);

            v.selection.bg_fill = egui::Color32::from_rgb(195, 220, 255);
            v.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 145, 220));
            v.window_corner_radius = egui::CornerRadius::same(10);
            v.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(205, 214, 228));
            v
        } else {
            let mut v = egui::Visuals::dark();
            v.panel_fill = egui::Color32::from_rgb(17, 19, 24);
            v.window_fill = egui::Color32::from_rgb(23, 26, 33);
            v.faint_bg_color = egui::Color32::from_rgb(29, 33, 42);
            v.extreme_bg_color = egui::Color32::from_rgb(13, 15, 19);

            v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(26, 30, 39);
            v.widgets.noninteractive.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(42, 48, 62));
            v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);

            v.widgets.inactive.bg_fill = egui::Color32::from_rgb(31, 36, 47);
            v.widgets.inactive.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 56, 73));
            v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

            v.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 52, 68);
            v.widgets.hovered.bg_stroke =
                egui::Stroke::new(1.0, egui::Color32::from_rgb(72, 85, 110));
            v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

            v.widgets.active.bg_fill = egui::Color32::from_rgb(52, 62, 82);
            v.widgets.active.corner_radius = egui::CornerRadius::same(6);

            v.selection.bg_fill = egui::Color32::from_rgb(36, 72, 120);
            v.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(60, 115, 185));
            v.window_corner_radius = egui::CornerRadius::same(10);
            v.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 56, 73));
            v
        };
        let egui_theme = if self.light_mode {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        };
        ctx.set_theme(egui_theme);
        ctx.set_visuals_of(egui_theme, visuals.clone());
        root_ui.style_mut().visuals = visuals;

        let palette = if self.light_mode {
            UiPalette::light()
        } else {
            UiPalette::dark()
        };
        let theme = if self.light_mode {
            diff_view::DiffTheme::light()
        } else {
            diff_view::DiffTheme::dark()
        };

        let available_size = root_ui.available_size();
        egui::Frame::central_panel(root_ui.style()).show(root_ui, |ui| {
            ui.set_min_size(available_size - egui::Vec2::splat(12.0));
            ui.vertical(|ui| {
                let mut open_project = None;
                let mut close_tab = None;
                let mut activate_tab = None;
                let mut refresh_tab = None;
                let active_busy = self
                    .active_tab
                    .and_then(|id| self.tabs.iter().find(|tab| tab.id == id))
                    .is_some_and(|tab| tab.busy);

                // --- TOP NAVBAR ---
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
                            {
                                open_project = rfd::FileDialog::new().pick_folder();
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
                                .on_hover_text("Generate daily report of committed changes across your repositories")
                                .clicked()
                            {
                                self.show_report = true;
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let refresh_btn = egui::Button::new(if active_busy {
                                    "⏳ Refreshing…"
                                } else {
                                    "🔄 Refresh"
                                });
                                if ui.add_enabled(!active_busy && self.active_tab.is_some(), refresh_btn).clicked() {
                                    refresh_tab = self.active_tab;
                                }

                                let theme_label = if self.light_mode { "☀ Light" } else { "🌙 Dark" };
                                if ui.button(theme_label).on_hover_text("Toggle Light / Dark theme").clicked() {
                                    self.light_mode = !self.light_mode;
                                    self.save_session();
                                }
                            });
                        });
                    });

                ui.add_space(6.0);

                // --- WORKSPACE TABS STRIP ---
                if !self.tabs.is_empty() {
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
                                        for tab in &self.tabs {
                                            let is_selected = self.active_tab == Some(tab.id);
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
                                                            activate_tab = Some(tab.id);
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
                                                                        egui::RichText::new(total_count.to_string())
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
                                                            close_tab = Some(tab.id);
                                                        }
                                                    });
                                                });
                                        }
                                    });
                                });
                        });
                    ui.add_space(6.0);
                }

                if let Some(id) = activate_tab
                    && self.active_tab != Some(id)
                {
                    self.active_tab = Some(id);
                    self.save_session();
                }
                if let Some(id) = close_tab {
                    self.close_tab(id);
                }
                if let Some(path) = open_project {
                    self.open_project(path);
                }
                if let Some(id) = refresh_tab {
                    self.refresh_tab(id);
                }

                // --- EMPTY STATE ---
                let Some(active_id) = self.active_tab else {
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
                                        self.open_project(path);
                                    }

                                    let rep_btn = egui::Button::new(
                                        egui::RichText::new("📋 Daily EOD Report")
                                            .strong()
                                            .color(palette.secondary_btn_text),
                                    )
                                    .fill(palette.secondary_btn_bg)
                                    .stroke(egui::Stroke::new(1.0, palette.secondary_btn_border));

                                    if ui.add(rep_btn).clicked() {
                                        self.show_report = true;
                                    }
                                });
                            });
                    });
                    return;
                };

                let Some(tab_index) = self.tabs.iter().position(|tab| tab.id == active_id) else {
                    return;
                };

                let (project, state, mut selected, mut message, status, busy, cached_diff, mut collapsed_files) = {
                    let tab = &self.tabs[tab_index];
                    (
                        tab.project.clone(),
                        tab.state.clone(),
                        tab.selected_file.clone(),
                        tab.message.clone(),
                        tab.status.clone(),
                        tab.busy,
                        tab.cached_diff.clone(),
                        tab.collapsed_files.clone(),
                    )
                };

                let staged = state.as_ref().map(|s| s.staged.clone()).unwrap_or_default();
                let unstaged = state.as_ref().map(|s| s.unstaged.clone()).unwrap_or_default();
                let untracked = state.as_ref().map(|s| s.untracked.clone()).unwrap_or_default();
                let branch_name = state
                    .as_ref()
                    .map(|s| s.branch.clone())
                    .unwrap_or_else(|| "HEAD".into());
                let ahead_count = state.as_ref().map(|s| s.ahead_count).unwrap_or(0);

                let mut action_push = false;

                // --- REPOSITORY SUMMARY BAR ---
                egui::Frame::new()
                    .fill(if self.light_mode { egui::Color32::from_rgb(240, 243, 248) } else { egui::Color32::from_rgb(20, 23, 30) })
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .corner_radius(egui::CornerRadius::same(6))
                    .stroke(egui::Stroke::new(1.0, if self.light_mode { egui::Color32::from_rgb(215, 222, 234) } else { egui::Color32::from_rgb(34, 39, 52) }))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(project.display().to_string())
                                    .monospace()
                                    .color(if self.light_mode { egui::Color32::from_rgb(80, 90, 110) } else { egui::Color32::from_rgb(140, 150, 170) }),
                            );

                            ui.separator();
                            ui.label(
                                egui::RichText::new(format!("🌿 {branch_name}"))
                                    .color(if self.light_mode { egui::Color32::from_rgb(20, 95, 175) } else { egui::Color32::from_rgb(110, 185, 235) })
                                    .strong(),
                            );

                            ui.separator();
                            let staged_len = staged.len();
                            let unstaged_len = unstaged.len();
                            let untracked_len = untracked.len();

                            ui.label(
                                egui::RichText::new(format!(
                                    "{staged_len} staged · {unstaged_len} unstaged · {untracked_len} untracked"
                                ))
                                .size(11.0)
                                .color(if staged_len > 0 {
                                    if self.light_mode { egui::Color32::from_rgb(25, 125, 55) } else { egui::Color32::from_rgb(120, 210, 150) }
                                } else {
                                    if self.light_mode { egui::Color32::from_rgb(120, 130, 150) } else { egui::Color32::from_rgb(150, 160, 180) }
                                }),
                            );

                            // Push button right-aligned in summary bar
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let push_label = if ahead_count > 0 {
                                    format!("🚀 Push ({ahead_count})")
                                } else {
                                    "🚀 Push".to_string()
                                };

                                let (btn_bg, btn_fg, btn_border) = if ahead_count > 0 {
                                    if self.light_mode {
                                        (egui::Color32::from_rgb(30, 110, 215), egui::Color32::WHITE, egui::Color32::from_rgb(25, 95, 185))
                                    } else {
                                        (egui::Color32::from_rgb(32, 85, 170), egui::Color32::WHITE, egui::Color32::from_rgb(45, 115, 220))
                                    }
                                } else {
                                    if self.light_mode {
                                        (egui::Color32::from_rgb(225, 230, 240), egui::Color32::from_rgb(50, 60, 80), egui::Color32::from_rgb(195, 205, 220))
                                    } else {
                                        (egui::Color32::from_rgb(30, 36, 48), egui::Color32::from_rgb(180, 195, 215), egui::Color32::from_rgb(48, 58, 78))
                                    }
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
                                    action_push = true;
                                }
                            });
                        });
                    });

                ui.add_space(6.0);

                // --- MAIN TWO-COLUMN SPLIT: FILE STAGING + DIFF PREVIEW ---
                let available_height = ui.available_height();
                let commit_area_height = 160.0;
                let preview_height = (available_height - commit_area_height - 35.0).max(180.0);

                let mut action_stage_file = None;
                let mut action_unstage_file = None;
                let mut action_discard_file = None;
                let mut action_stage_all = false;
                let mut action_unstage_all = false;
                let mut action_discard_all = false;
                let mut action_delete_all_untracked = false;
                let mut action_stage_and_gen = false;
                let mut generate_clicked = false;
                let mut commit_clicked = false;

                ui.horizontal(|ui| {
                    // --- LEFT PANE: STAGED / UNSTAGED / UNTRACKED FILES ---
                    egui::Frame::new()
                        .fill(if self.light_mode { egui::Color32::from_rgb(240, 243, 248) } else { egui::Color32::from_rgb(22, 25, 33) })
                        .stroke(egui::Stroke::new(1.0, if self.light_mode { egui::Color32::from_rgb(215, 222, 234) } else { egui::Color32::from_rgb(38, 44, 58) }))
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
                                        // 1. STAGED FILES
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("STAGED FILES")
                                                    .strong()
                                                    .size(11.0)
                                                    .color(if self.light_mode { egui::Color32::from_rgb(25, 125, 55) } else { egui::Color32::from_rgb(130, 215, 160) }),
                                            );
                                            egui::Frame::new()
                                                .fill(if self.light_mode { egui::Color32::from_rgb(220, 245, 225) } else { egui::Color32::from_rgb(25, 55, 38) })
                                                .inner_margin(egui::Margin::symmetric(5, 1))
                                                .corner_radius(egui::CornerRadius::same(6))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(staged.len().to_string())
                                                            .size(10.0)
                                                            .strong()
                                                            .color(if self.light_mode { egui::Color32::from_rgb(25, 125, 55) } else { egui::Color32::from_rgb(140, 225, 170) }),
                                                    );
                                                });

                                            if !staged.is_empty() {
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if diff_view::render_sublime_button(ui, &theme, "Unstage All", "Unstage all files back to working directory").clicked() {
                                                        action_unstage_all = true;
                                                    }
                                                });
                                            }
                                        });

                                        ui.add_space(3.0);

                                        if staged.is_empty() {
                                            ui.label(
                                                egui::RichText::new("  No staged files")
                                                    .size(11.0)
                                                    .color(theme.gutter_text_context),
                                            );
                                        } else {
                                            for file in &staged {
                                                let is_active = selected == Some(SelectedFile::Staged(file.path.clone()));
                                                let row_bg = if is_active {
                                                    if self.light_mode { egui::Color32::from_rgb(222, 232, 248) } else { egui::Color32::from_rgb(34, 48, 42) }
                                                } else {
                                                    egui::Color32::TRANSPARENT
                                                };

                                                egui::Frame::new()
                                                    .fill(row_bg)
                                                    .inner_margin(egui::Margin::symmetric(4, 3))
                                                    .corner_radius(egui::CornerRadius::same(4))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            let status_enum = match file.status.chars().next() {
                                                                Some('A') => diff_view::DiffFileStatus::Added,
                                                                Some('D') => diff_view::DiffFileStatus::Deleted,
                                                                Some('R') => diff_view::DiffFileStatus::Renamed,
                                                                _ => diff_view::DiffFileStatus::Modified,
                                                            };
                                                            diff_view::render_status_badge(ui, status_enum);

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
                                                            let click = ui.label(egui::RichText::new(base_part).strong().color(theme.file_text_name));
                                                            if click.clicked() {
                                                                selected = Some(SelectedFile::Staged(file.path.clone()));
                                                            }

                                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                if ui.small_button("－").on_hover_text("Unstage file").clicked() {
                                                                    action_unstage_file = Some(file.path.clone());
                                                                }
                                                            });
                                                        });
                                                    });
                                            }
                                        }

                                        ui.add_space(8.0);
                                        ui.separator();
                                        ui.add_space(6.0);

                                        // 2. WORKING DIRECTORY
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("WORKING DIRECTORY")
                                                    .strong()
                                                    .size(11.0)
                                                    .color(if self.light_mode { egui::Color32::from_rgb(25, 95, 175) } else { egui::Color32::from_rgb(140, 185, 235) }),
                                            );
                                            egui::Frame::new()
                                                .fill(if self.light_mode { egui::Color32::from_rgb(220, 235, 252) } else { egui::Color32::from_rgb(28, 42, 62) })
                                                .inner_margin(egui::Margin::symmetric(5, 1))
                                                .corner_radius(egui::CornerRadius::same(6))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(unstaged.len().to_string())
                                                            .size(10.0)
                                                            .strong()
                                                            .color(if self.light_mode { egui::Color32::from_rgb(25, 95, 175) } else { egui::Color32::from_rgb(150, 195, 245) }),
                                                    );
                                                });

                                            if !unstaged.is_empty() {
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if diff_view::render_sublime_button(ui, &theme, "Stage All", "Stage all working directory changes").clicked() {
                                                        action_stage_all = true;
                                                    }
                                                    if diff_view::render_sublime_button(ui, &theme, "Discard All", "Discard all unstaged working directory changes").clicked() {
                                                        action_discard_all = true;
                                                    }
                                                });
                                            }
                                        });

                                        ui.add_space(3.0);

                                        if unstaged.is_empty() {
                                            ui.label(
                                                egui::RichText::new("  No unstaged changes")
                                                    .size(11.0)
                                                    .color(theme.gutter_text_context),
                                            );
                                        } else {
                                            for file in &unstaged {
                                                let is_active = selected == Some(SelectedFile::Unstaged(file.path.clone()));
                                                let row_bg = if is_active {
                                                    if self.light_mode { egui::Color32::from_rgb(222, 232, 248) } else { egui::Color32::from_rgb(32, 42, 58) }
                                                } else {
                                                    egui::Color32::TRANSPARENT
                                                };

                                                egui::Frame::new()
                                                    .fill(row_bg)
                                                    .inner_margin(egui::Margin::symmetric(4, 3))
                                                    .corner_radius(egui::CornerRadius::same(4))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            let status_enum = match file.status.chars().next() {
                                                                Some('D') => diff_view::DiffFileStatus::Deleted,
                                                                _ => diff_view::DiffFileStatus::Modified,
                                                            };
                                                            diff_view::render_status_badge(ui, status_enum);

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
                                                            let click = ui.label(egui::RichText::new(base_part).strong().color(theme.file_text_name));
                                                            if click.clicked() {
                                                                selected = Some(SelectedFile::Unstaged(file.path.clone()));
                                                            }

                                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                if ui.small_button("＋").on_hover_text("Stage file").clicked() {
                                                                    action_stage_file = Some(file.path.clone());
                                                                }
                                                                if ui.small_button("✕").on_hover_text("Discard changes").clicked() {
                                                                    action_discard_file = Some((file.path.clone(), false));
                                                                }
                                                            });
                                                        });
                                                    });
                                            }
                                        }

                                        ui.add_space(8.0);
                                        ui.separator();
                                        ui.add_space(6.0);

                                        // 3. UNTRACKED FILES
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("UNTRACKED FILES")
                                                    .strong()
                                                    .size(11.0)
                                                    .color(if self.light_mode { egui::Color32::from_rgb(180, 110, 20) } else { egui::Color32::from_rgb(240, 190, 80) }),
                                            );
                                            egui::Frame::new()
                                                .fill(if self.light_mode { egui::Color32::from_rgb(254, 244, 222) } else { egui::Color32::from_rgb(55, 42, 18) })
                                                .inner_margin(egui::Margin::symmetric(5, 1))
                                                .corner_radius(egui::CornerRadius::same(6))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(untracked.len().to_string())
                                                            .size(10.0)
                                                            .strong()
                                                            .color(if self.light_mode { egui::Color32::from_rgb(180, 110, 20) } else { egui::Color32::from_rgb(250, 195, 80) }),
                                                    );
                                                });

                                            if !untracked.is_empty() {
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if diff_view::render_sublime_button(ui, &theme, "Stage All", "Stage all untracked files into git index").clicked() {
                                                        action_stage_all = true;
                                                    }
                                                    if diff_view::render_sublime_button(ui, &theme, "Delete All", "Delete all untracked files from disk").clicked() {
                                                        action_delete_all_untracked = true;
                                                    }
                                                });
                                            }
                                        });

                                        ui.add_space(3.0);

                                        if untracked.is_empty() {
                                            ui.label(
                                                egui::RichText::new("  No untracked files")
                                                    .size(11.0)
                                                    .color(theme.gutter_text_context),
                                            );
                                        } else {
                                            for file in &untracked {
                                                let is_active = selected == Some(SelectedFile::Untracked(file.path.clone()));
                                                let row_bg = if is_active {
                                                    if self.light_mode { egui::Color32::from_rgb(222, 232, 248) } else { egui::Color32::from_rgb(46, 38, 22) }
                                                } else {
                                                    egui::Color32::TRANSPARENT
                                                };

                                                egui::Frame::new()
                                                    .fill(row_bg)
                                                    .inner_margin(egui::Margin::symmetric(4, 3))
                                                    .corner_radius(egui::CornerRadius::same(4))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            diff_view::render_status_badge(ui, diff_view::DiffFileStatus::Untracked);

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
                                                            let click = ui.label(egui::RichText::new(base_part).strong().color(theme.file_text_name));
                                                            if click.clicked() {
                                                                selected = Some(SelectedFile::Untracked(file.path.clone()));
                                                            }

                                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                if ui.small_button("＋").on_hover_text("Stage untracked file").clicked() {
                                                                    action_stage_file = Some(file.path.clone());
                                                                }
                                                                if ui.small_button("🗑").on_hover_text("Delete file from disk").clicked() {
                                                                    action_discard_file = Some((file.path.clone(), true));
                                                                }
                                                            });
                                                        });
                                                    });
                                            }
                                        }
                                    });
                            });
                        });

                    // --- RIGHT PANE: SUBLIME MERGE DIFF PREVIEW ---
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
                                                        // Tab 1: Summary (All Changes)
                                                        let is_summary_active = selected.is_none();
                                                        let summary_bg = if is_summary_active {
                                                            if self.light_mode { egui::Color32::from_rgb(220, 228, 242) } else { egui::Color32::from_rgb(38, 48, 68) }
                                                        } else {
                                                            egui::Color32::TRANSPARENT
                                                        };
                                                        let summary_color = if is_summary_active {
                                                            if self.light_mode { egui::Color32::from_rgb(20, 25, 35) } else { egui::Color32::WHITE }
                                                        } else {
                                                            theme.gutter_text_context
                                                        };

                                                        egui::Frame::new()
                                                            .fill(summary_bg)
                                                            .corner_radius(egui::CornerRadius::same(4))
                                                            .inner_margin(egui::Margin::symmetric(8, 3))
                                                            .show(ui, |ui| {
                                                                let click = ui.label(egui::RichText::new("Summary").size(11.0).strong().color(summary_color));
                                                                if click.clicked() {
                                                                    selected = None;
                                                                }
                                                            });

                                                        // Tabs for Staged Files
                                                        for f in &staged {
                                                            let is_active = selected == Some(SelectedFile::Staged(f.path.clone()));
                                                            let tab_bg = if is_active {
                                                                if self.light_mode { egui::Color32::from_rgb(220, 228, 242) } else { egui::Color32::from_rgb(38, 48, 68) }
                                                            } else {
                                                                egui::Color32::TRANSPARENT
                                                            };
                                                            egui::Frame::new()
                                                                .fill(tab_bg)
                                                                .corner_radius(egui::CornerRadius::same(4))
                                                                .inner_margin(egui::Margin::symmetric(6, 2))
                                                                .show(ui, |ui| {
                                                                    ui.horizontal(|ui| {
                                                                        diff_view::render_status_badge(ui, diff_view::DiffFileStatus::Modified);
                                                                        let base_name = f.path.rsplit('/').next().unwrap_or(&f.path);
                                                                        let label_color = if is_active {
                                                                            if self.light_mode { egui::Color32::from_rgb(20, 25, 35) } else { egui::Color32::WHITE }
                                                                        } else {
                                                                            theme.gutter_text_context
                                                                        };
                                                                        if ui.label(egui::RichText::new(base_name).size(11.0).color(label_color)).clicked() {
                                                                            selected = Some(SelectedFile::Staged(f.path.clone()));
                                                                        }
                                                                    });
                                                                });
                                                        }

                                                        // Tabs for Working Directory Files
                                                        for f in &unstaged {
                                                            let is_active = selected == Some(SelectedFile::Unstaged(f.path.clone()));
                                                            let tab_bg = if is_active {
                                                                if self.light_mode { egui::Color32::from_rgb(220, 228, 242) } else { egui::Color32::from_rgb(38, 48, 68) }
                                                            } else {
                                                                egui::Color32::TRANSPARENT
                                                            };
                                                            egui::Frame::new()
                                                                .fill(tab_bg)
                                                                .corner_radius(egui::CornerRadius::same(4))
                                                                .inner_margin(egui::Margin::symmetric(6, 2))
                                                                .show(ui, |ui| {
                                                                    ui.horizontal(|ui| {
                                                                        diff_view::render_status_badge(ui, diff_view::DiffFileStatus::Modified);
                                                                        let base_name = f.path.rsplit('/').next().unwrap_or(&f.path);
                                                                        let label_color = if is_active {
                                                                            if self.light_mode { egui::Color32::from_rgb(20, 25, 35) } else { egui::Color32::WHITE }
                                                                        } else {
                                                                            theme.gutter_text_context
                                                                        };
                                                                        if ui.label(egui::RichText::new(base_name).size(11.0).color(label_color)).clicked() {
                                                                            selected = Some(SelectedFile::Unstaged(f.path.clone()));
                                                                        }
                                                                    });
                                                                });
                                                        }

                                                        // Tabs for Untracked Files
                                                        for f in &untracked {
                                                            let is_active = selected == Some(SelectedFile::Untracked(f.path.clone()));
                                                            let tab_bg = if is_active {
                                                                if self.light_mode { egui::Color32::from_rgb(220, 228, 242) } else { egui::Color32::from_rgb(38, 48, 68) }
                                                            } else {
                                                                egui::Color32::TRANSPARENT
                                                            };
                                                            egui::Frame::new()
                                                                .fill(tab_bg)
                                                                .corner_radius(egui::CornerRadius::same(4))
                                                                .inner_margin(egui::Margin::symmetric(6, 2))
                                                                .show(ui, |ui| {
                                                                    ui.horizontal(|ui| {
                                                                        diff_view::render_status_badge(ui, diff_view::DiffFileStatus::Untracked);
                                                                        let base_name = f.path.rsplit('/').next().unwrap_or(&f.path);
                                                                        let label_color = if is_active {
                                                                            if self.light_mode { egui::Color32::from_rgb(20, 25, 35) } else { egui::Color32::WHITE }
                                                                        } else {
                                                                            theme.gutter_text_context
                                                                        };
                                                                        if ui.label(egui::RichText::new(base_name).size(11.0).color(label_color)).clicked() {
                                                                            selected = Some(SelectedFile::Untracked(f.path.clone()));
                                                                        }
                                                                    });
                                                                });
                                                        }
                                                    });
                                                });
                                        },
                                    );

                                    let wrap_label = if self.wrap_lines { "↩ Wrap: ON" } else { "➡ Wrap: OFF" };
                                    let wrap_btn = egui::Button::new(
                                        egui::RichText::new(wrap_label)
                                            .size(11.0)
                                            .color(if self.wrap_lines {
                                                if self.light_mode { egui::Color32::from_rgb(25, 125, 45) } else { egui::Color32::from_rgb(140, 230, 160) }
                                            } else {
                                                theme.gutter_text_context
                                            }),
                                    )
                                    .fill(if self.wrap_lines {
                                        if self.light_mode { egui::Color32::from_rgb(225, 245, 225) } else { egui::Color32::from_rgb(26, 48, 34) }
                                    } else {
                                        theme.btn_bg
                                    })
                                    .stroke(egui::Stroke::new(1.0, theme.btn_border))
                                    .corner_radius(egui::CornerRadius::same(4))
                                    .min_size(egui::Vec2::new(0.0, 22.0));

                                    if ui.add(wrap_btn).on_hover_text("Toggle line wrapping vs horizontal scrolling").clicked() {
                                        self.wrap_lines = !self.wrap_lines;
                                        self.save_session();
                                    }
                                });

                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(4.0);

                                // Compute or retrieve parsed files for diff view
                                let parsed_files = match &selected {
                                    Some(SelectedFile::Staged(p)) => {
                                        let diff_str = match &cached_diff {
                                            Some((cached_sel, s)) if cached_sel == &SelectedFile::Staged(p.clone()) => s.clone(),
                                            _ => {
                                                let s = get_diff_for_selection(&project, &SelectedFile::Staged(p.clone()));
                                                self.tabs[tab_index].cached_diff = Some((SelectedFile::Staged(p.clone()), s.clone()));
                                                s
                                            }
                                        };
                                        diff_view::parse_unified_diff(&diff_str, Some(p.as_str()), true, Some(diff_view::DiffFileStatus::Modified))
                                    }
                                    Some(SelectedFile::Unstaged(p)) => {
                                        let diff_str = match &cached_diff {
                                            Some((cached_sel, s)) if cached_sel == &SelectedFile::Unstaged(p.clone()) => s.clone(),
                                            _ => {
                                                let s = get_diff_for_selection(&project, &SelectedFile::Unstaged(p.clone()));
                                                self.tabs[tab_index].cached_diff = Some((SelectedFile::Unstaged(p.clone()), s.clone()));
                                                s
                                            }
                                        };
                                        diff_view::parse_unified_diff(&diff_str, Some(p.as_str()), false, Some(diff_view::DiffFileStatus::Modified))
                                    }
                                    Some(SelectedFile::Untracked(p)) => {
                                        let diff_str = match &cached_diff {
                                            Some((cached_sel, s)) if cached_sel == &SelectedFile::Untracked(p.clone()) => s.clone(),
                                            _ => {
                                                let s = get_diff_for_selection(&project, &SelectedFile::Untracked(p.clone()));
                                                self.tabs[tab_index].cached_diff = Some((SelectedFile::Untracked(p.clone()), s.clone()));
                                                s
                                            }
                                        };
                                        diff_view::parse_unified_diff(&diff_str, Some(p.as_str()), false, Some(diff_view::DiffFileStatus::Untracked))
                                    }
                                    None => {
                                        // Summary view: combine all files
                                        let mut files = Vec::new();
                                        if let Some(s) = &state {
                                            if !s.staged_diff.is_empty() {
                                                files.extend(diff_view::parse_unified_diff(&s.staged_diff, None, true, Some(diff_view::DiffFileStatus::Modified)));
                                            }
                                            if !s.unstaged_diff.is_empty() {
                                                files.extend(diff_view::parse_unified_diff(&s.unstaged_diff, None, false, Some(diff_view::DiffFileStatus::Modified)));
                                            }
                                            for u in &s.untracked {
                                                let diff_str = get_diff_for_selection(&project, &SelectedFile::Untracked(u.path.clone()));
                                                files.extend(diff_view::parse_unified_diff(&diff_str, Some(&u.path), false, Some(diff_view::DiffFileStatus::Untracked)));
                                            }
                                        }
                                        files
                                    }
                                };

                                let mut diff_actions = Vec::new();
                                let scroll_area = if self.wrap_lines {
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
                                                &theme,
                                                &parsed_files,
                                                &collapsed_files,
                                                self.wrap_lines,
                                                &mut diff_actions,
                                            );
                                        });
                                    });

                                for action in diff_actions {
                                    match action {
                                        diff_view::DiffAction::StageFile(p) => action_stage_file = Some(p),
                                        diff_view::DiffAction::UnstageFile(p) => action_unstage_file = Some(p),
                                        diff_view::DiffAction::DiscardFile(p, is_untracked) => action_discard_file = Some((p, is_untracked)),
                                        diff_view::DiffAction::StageHunk(patch) => self.stage_hunk(active_id, patch),
                                        diff_view::DiffAction::UnstageHunk(patch) => self.unstage_hunk(active_id, patch),
                                        diff_view::DiffAction::DiscardHunk(patch) => self.discard_hunk(active_id, patch),
                                        diff_view::DiffAction::ToggleCollapse(p) => {
                                            if collapsed_files.contains(&p) {
                                                collapsed_files.remove(&p);
                                            } else {
                                                collapsed_files.insert(p);
                                            }
                                        }
                                    }
                                }
                            });
                        });
                });

                self.tabs[tab_index].selected_file = selected;
                self.tabs[tab_index].collapsed_files = collapsed_files;

                ui.add_space(6.0);

                // --- COMMIT MESSAGE PANEL ---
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
                                let has_staged = !staged.is_empty();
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
                                    commit_resp = commit_resp.on_hover_text("Stage files first with '+' to include them in the commit");
                                }
                                if commit_resp.clicked() {
                                    commit_clicked = true;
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
                                        .on_hover_text(format!("Push {ahead_count} unpushed commit(s) to remote (git push)"))
                                        .clicked()
                                    {
                                        action_push = true;
                                    }
                                }

                                if !has_staged && (!unstaged.is_empty() || !untracked.is_empty()) {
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
                                        action_stage_and_gen = true;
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
                                    gen_resp = gen_resp.on_hover_text("Stage files using '+' to generate a Conventional Commit message for them");
                                }
                                if gen_resp.clicked() {
                                    generate_clicked = true;
                                }
                            });
                        });

                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut message)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("Click '✦ Generate from Staged' or type your Conventional Commit message here (e.g. feat: add authentication)…"),
                        );
                    });

                self.tabs[tab_index].message = message;

                // --- FOOTER / STATUS BAR ---
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(palette.panel_bg)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let status_dot = if busy {
                                egui::RichText::new("🟡").size(10.0)
                            } else if status.contains("error") || status.contains("Error") || status.contains("failed") {
                                egui::RichText::new("🔴").size(10.0)
                            } else {
                                egui::RichText::new("🟢").size(10.0)
                            };
                            ui.label(status_dot);
                            ui.label(
                                egui::RichText::new(&status)
                                    .size(11.0)
                                    .color(palette.status_text),
                            );

                            if busy {
                                ui.spinner();
                            }
                        });
                    });

                // Dispatch staging / commit actions
                if let Some(path) = action_stage_file {
                    self.stage_file(active_id, path);
                }
                if let Some(path) = action_unstage_file {
                    self.unstage_file(active_id, path);
                }
                if let Some((path, is_untracked)) = action_discard_file {
                    self.discard_file(active_id, path, is_untracked);
                }
                if action_stage_all {
                    self.stage_all(active_id);
                }
                if action_unstage_all {
                    self.unstage_all(active_id);
                }
                if action_discard_all {
                    self.discard_all_working(active_id);
                }
                if action_delete_all_untracked {
                    self.delete_all_untracked(active_id);
                }
                if action_stage_and_gen {
                    self.stage_all_and_generate(active_id);
                }
                if generate_clicked {
                    self.generate(active_id);
                }
                if commit_clicked {
                    self.commit(active_id);
                }
                if action_push {
                    self.push_tab(active_id);
                }
            });
        });

        // --- DAILY REPORT MODAL WINDOW ---
        if self.show_report {
            let mut show_report = self.show_report;
            let mut generate_report_clicked = false;
            let mut preview_report_clicked = false;
            let mut choose_folder_clicked = false;

            egui::Window::new("📋 Daily End-of-Day (EOD) Report")
                .open(&mut show_report)
                .resizable(true)
                .default_size([840.0, 600.0])
                .show(&ctx, |ui| {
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
                                    let tab_count = self.tabs.len();
                                    ui.radio_value(
                                        &mut self.report_use_tabs,
                                        true,
                                        format!("Open Tabs ({tab_count})"),
                                    );
                                    ui.radio_value(&mut self.report_use_tabs, false, "Scan Folder");

                                    if !self.report_use_tabs {
                                        if ui.button("📁 Browse…").clicked() {
                                            choose_folder_clicked = true;
                                        }
                                        if let Some(folder) = &self.report_folder {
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
                                        egui::TextEdit::singleline(&mut self.report_since)
                                            .desired_width(90.0),
                                    );

                                    if ui.small_button("Today").on_hover_text("Since midnight").clicked() {
                                        self.report_since = "midnight".into();
                                    }
                                    if ui.small_button("Yesterday").on_hover_text("Since yesterday").clicked() {
                                        self.report_since = "yesterday".into();
                                    }
                                    if ui.small_button("3 Days").on_hover_text("Past 3 days").clicked() {
                                        self.report_since = "3 days ago".into();
                                    }

                                    ui.add_space(8.0);
                                    ui.separator();
                                    ui.add_space(8.0);

                                    ui.label("Author:");
                                    ui.add_enabled(
                                        !self.report_all_authors,
                                        egui::TextEdit::singleline(&mut self.report_author)
                                            .desired_width(150.0),
                                    );
                                    ui.checkbox(&mut self.report_all_authors, "All authors");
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

                            if ui.add_enabled(!self.report_busy, gen_btn).clicked() {
                                generate_report_clicked = true;
                            }

                            if ui
                                .add_enabled(!self.report_busy, egui::Button::new("Preview Raw Commits"))
                                .on_hover_text("Display raw git commits without calling OpenAI")
                                .clicked()
                            {
                                preview_report_clicked = true;
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let has_content = !self.report_output.trim().is_empty();
                                let copy_btn_text = if self.report_copied {
                                    "✓ Copied to Clipboard"
                                } else {
                                    "📋 Copy to Clipboard"
                                };
                                let copy_btn = egui::Button::new(
                                    egui::RichText::new(copy_btn_text)
                                        .strong()
                                        .color(if self.report_copied {
                                            palette.copy_btn_copied_text
                                        } else {
                                            palette.copy_btn_text
                                        }),
                                )
                                .fill(if self.report_copied {
                                    palette.copy_btn_copied_bg
                                } else {
                                    palette.copy_btn_bg
                                });

                                if ui.add_enabled(has_content, copy_btn).clicked() {
                                    ctx.copy_text(self.report_output.clone());
                                    self.report_copied = true;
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
                                    egui::TextEdit::multiline(&mut self.report_output)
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
                            let status_dot = if self.report_busy {
                                egui::RichText::new("🟡").size(10.0)
                            } else if self.report_status.contains("Error")
                                || self.report_status.contains("failed")
                                || self.report_status.contains("No commits")
                            {
                                egui::RichText::new("🟠").size(10.0)
                            } else {
                                egui::RichText::new("🟢").size(10.0)
                            };
                            ui.label(status_dot);
                            ui.label(
                                egui::RichText::new(&self.report_status)
                                    .size(11.0)
                                    .color(palette.status_text),
                            );
                            if self.report_busy {
                                ui.spinner();
                            }
                        });
                    });
                });

            if choose_folder_clicked {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.report_folder = Some(folder);
                }
            }
            if preview_report_clicked {
                self.fetch_report_activity(false);
            }
            if generate_report_clicked {
                self.fetch_report_activity(true);
            }

            self.show_report = show_report;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_saved_session_serde() {
        let session = SavedSession {
            open_projects: vec![
                PathBuf::from("/path/to/project1"),
                PathBuf::from("/path/to/project2"),
            ],
            active_project: Some(PathBuf::from("/path/to/project1")),
            light_mode: Some(true),
            wrap_lines: Some(false),
        };
        let json = serde_json::to_string(&session).unwrap();
        let loaded: SavedSession = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.open_projects.len(), 2);
        assert_eq!(
            loaded.active_project,
            Some(PathBuf::from("/path/to/project1"))
        );
        assert_eq!(loaded.light_mode, Some(true));
        assert_eq!(loaded.wrap_lines, Some(false));
    }
}
