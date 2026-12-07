use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    env, fs,
    path::PathBuf,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SelectedFile {
    Staged(String),
    Unstaged(String),
    Untracked(String),
}

impl SelectedFile {
    #[allow(dead_code)]
    pub(super) fn path(&self) -> &str {
        match self {
            SelectedFile::Staged(p) | SelectedFile::Unstaged(p) | SelectedFile::Untracked(p) => p,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct FileItem {
    pub(super) path: String,
    pub(super) status: String,
}

#[derive(Clone)]
pub(super) struct ProjectState {
    pub(super) staged: Vec<FileItem>,
    pub(super) unstaged: Vec<FileItem>,
    pub(super) untracked: Vec<FileItem>,
    pub(super) staged_diff: String,
    pub(super) unstaged_diff: String,
    pub(super) branch: String,
    pub(super) ahead_count: usize,
}

impl ProjectState {
    pub(super) fn total_changes(&self) -> usize {
        self.staged.len() + self.unstaged.len() + self.untracked.len()
    }
}

pub(super) struct WorkspaceTab {
    pub(super) id: u64,
    pub(super) project: PathBuf,
    pub(super) state: Option<ProjectState>,
    pub(super) selected_file: Option<SelectedFile>,
    pub(super) cached_diff: Option<(SelectedFile, String)>,
    pub(super) message: String,
    pub(super) status: String,
    pub(super) busy: bool,
    pub(super) collapsed_files: HashSet<String>,
}

pub(super) enum WorkerResult {
    Loaded(u64, Result<ProjectState, String>),
    Generated(u64, Result<String, String>),
    Committed(u64, Result<String, String>),
    Pushed(u64, Result<String, String>),
    ActionDone(u64),
    ReportLoaded(Result<String, String>),
    ReportGenerated(Result<String, String>),
}

/// User interactions emitted by GUI subviews and dispatched by [`super::LazyCommitApp`].
pub(super) enum WorkspaceAction {
    OpenProject(PathBuf),
    ActivateTab(u64),
    CloseTab(u64),
    RefreshTab(u64),
    ToggleTheme,
    ToggleWrapLines,
    OpenReportModal,
    StageFile(String),
    UnstageFile(String),
    DiscardFile { path: String, is_untracked: bool },
    StageAll,
    UnstageAll,
    DiscardAllWorking,
    DeleteAllUntracked,
    StageHunk(String),
    UnstageHunk(String),
    DiscardHunk(String),
    StageAllAndGenerate,
    GenerateMessage,
    Commit,
    Push,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub(super) struct SavedSession {
    #[serde(default)]
    pub(super) open_projects: Vec<PathBuf>,
    #[serde(default)]
    pub(super) active_project: Option<PathBuf>,
    #[serde(default)]
    pub(super) light_mode: Option<bool>,
    #[serde(default)]
    pub(super) wrap_lines: Option<bool>,
}

pub(super) fn get_session_file_path() -> Option<PathBuf> {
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

pub(super) fn load_saved_session() -> Option<SavedSession> {
    let path = get_session_file_path()?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub(super) fn save_session_to_disk(session: &SavedSession) {
    let Some(path) = get_session_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(session) {
        let _ = fs::write(path, json);
    }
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
