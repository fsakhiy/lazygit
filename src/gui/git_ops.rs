use super::state::{FileItem, ProjectState, SelectedFile};
use lazycommit::generate_commit_message;
use std::{env, path::Path, process::Command};

pub(super) fn git(root: &Path, args: &[&str]) -> Result<String, String> {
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

pub(super) fn apply_patch(root: &Path, args: &[&str], patch: &str) -> Result<(), String> {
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

pub(super) fn load_project(root: &Path) -> Result<ProjectState, String> {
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

pub(super) fn get_diff_for_selection(root: &Path, selection: &SelectedFile) -> String {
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

pub(super) fn generate_message(diff: String) -> Result<String, String> {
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
