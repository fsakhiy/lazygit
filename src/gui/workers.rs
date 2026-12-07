use super::{
    LazyCommitApp,
    git_ops::{apply_patch, generate_message, load_project},
    state::{SelectedFile, WorkerResult},
};
use lazycommit::{
    collect_all_activity, find_git_repos, format_activity_prompt, generate_daily_report,
};
use std::{env, path::PathBuf, process::Command, thread};

impl LazyCommitApp {
    pub(super) fn refresh_tab(&mut self, id: u64) {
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

    pub(super) fn stage_file(&mut self, id: u64, path: String) {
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

    pub(super) fn unstage_file(&mut self, id: u64, path: String) {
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

    pub(super) fn stage_all(&mut self, id: u64) {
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

    pub(super) fn unstage_all(&mut self, id: u64) {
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

    pub(super) fn stage_all_and_generate(&mut self, id: u64) {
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

    pub(super) fn stage_hunk(&mut self, id: u64, patch: String) {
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

    pub(super) fn unstage_hunk(&mut self, id: u64, patch: String) {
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

    pub(super) fn discard_hunk(&mut self, id: u64, patch: String) {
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

    pub(super) fn discard_file(&mut self, id: u64, path: String, is_untracked: bool) {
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

    pub(super) fn discard_all_working(&mut self, id: u64) {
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

    pub(super) fn delete_all_untracked(&mut self, id: u64) {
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

    pub(super) fn poll(&mut self) {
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

    pub(super) fn fetch_report_activity(&mut self, call_ai: bool) {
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

    pub(super) fn generate(&mut self, id: u64) {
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

    pub(super) fn commit(&mut self, id: u64) {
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

    pub(super) fn push_tab(&mut self, id: u64) {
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
