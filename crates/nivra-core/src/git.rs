use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct GitEntry {
    pub path: String,
    pub old_path: Option<String>,
    pub index_status: char,
    pub worktree_status: char,
}

impl GitEntry {
    pub fn is_staged(&self) -> bool {
        self.index_status != ' ' && self.index_status != '?'
    }

    pub fn is_untracked(&self) -> bool {
        self.index_status == '?' && self.worktree_status == '?'
    }

    pub fn has_unstaged(&self) -> bool {
        self.worktree_status != ' '
    }

    pub fn badge(&self) -> char {
        if self.is_untracked() {
            'U'
        } else if self.worktree_status != ' ' {
            self.worktree_status
        } else {
            self.index_status
        }
    }
}

pub struct GitState {
    pub root: PathBuf,
    repo_root: PathBuf,
    pub is_repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<GitEntry>,
}

impl GitState {
    pub fn new(root: PathBuf) -> Self {
        let repo_root = root.clone();
        let mut state = Self {
            root,
            repo_root,
            is_repo: false,
            branch: None,
            entries: Vec::new(),
        };
        state.refresh();
        state
    }

    pub fn refresh(&mut self) {
        let Ok(top_out) = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .current_dir(&self.root)
            .output()
        else {
            self.is_repo = false;
            self.branch = None;
            self.entries.clear();
            return;
        };

        if !top_out.status.success() {
            self.is_repo = false;
            self.branch = None;
            self.entries.clear();
            return;
        }

        let top_str = String::from_utf8_lossy(&top_out.stdout).trim().to_string();
        if !top_str.is_empty() {
            self.repo_root = PathBuf::from(top_str);
        } else {
            self.repo_root = self.root.clone();
        }
        self.is_repo = true;

        let branch = Command::new("git")
            .args(["symbolic-ref", "--short", "HEAD"])
            .current_dir(&self.repo_root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                Command::new("git")
                    .args(["rev-parse", "--abbrev-ref", "HEAD"])
                    .current_dir(&self.repo_root)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .filter(|s| !s.is_empty())
            });
        self.branch = branch;

        let Ok(status_out) = Command::new("git")
            .args([
                "-c",
                "core.quotePath=false",
                "status",
                "--porcelain=v1",
                "-uall",
                "-z",
            ])
            .current_dir(&self.repo_root)
            .output()
        else {
            self.entries.clear();
            return;
        };

        let raw = String::from_utf8_lossy(&status_out.stdout);
        let mut parts = raw.split('\0');
        let mut entries = Vec::new();
        while let Some(part) = parts.next() {
            if part.len() < 4 {
                continue;
            }
            let mut chars = part.chars();
            let Some(x) = chars.next() else { continue };
            let Some(y) = chars.next() else { continue };
            let path = part[3..].to_string();
            let old_path = if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
                parts
                    .next()
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
            } else {
                None
            };
            entries.push(GitEntry {
                path,
                old_path,
                index_status: x,
                worktree_status: y,
            });
        }
        self.entries = entries;
    }

    pub fn full_path(&self, rel: &str) -> PathBuf {
        self.repo_root.join(rel)
    }

    pub fn toggle_stage(&mut self, entry: &GitEntry) -> Result<String, String> {
        if entry.has_unstaged() || entry.is_untracked() {
            run_git(&self.repo_root, &["add", "--", entry.path.as_str()])?;
            self.refresh();
            return Ok(format!("Staged {}", entry.path));
        }

        let mut args = vec!["restore", "--staged", "--", entry.path.as_str()];
        if let Some(ref old) = entry.old_path {
            args.push(old.as_str());
        }
        if let Err(err) = run_git(&self.repo_root, &args) {
            // Unborn HEAD (empty repo with no commits yet): unstage via git rm --cached.
            let mut rm_args = vec!["rm", "--cached", "--", entry.path.as_str()];
            if let Some(ref old) = entry.old_path {
                rm_args.push(old.as_str());
            }
            run_git(&self.repo_root, &rm_args).map_err(|_| err)?;
        }
        self.refresh();
        Ok(format!("Unstaged {}", entry.path))
    }

    pub fn stage_all(&mut self) -> Result<String, String> {
        run_git(&self.repo_root, &["add", "-A"])?;
        self.refresh();
        Ok("Staged all changes".to_string())
    }

    pub fn restore_file(&mut self, entry: &GitEntry) -> Result<String, String> {
        if entry.is_untracked() {
            return Err("Untracked file: delete from Explorer instead".to_string());
        }
        if entry.index_status == 'A' && !entry.has_unstaged() {
            run_git(&self.repo_root, &["rm", "--cached", "--", &entry.path])?;
            self.refresh();
            return Ok(format!("Unstaged new file {}", entry.path));
        }
        if entry.index_status == 'D' {
            run_git(
                &self.repo_root,
                &["restore", "--source=HEAD", "--staged", "--worktree", "--", &entry.path],
            )?;
            self.refresh();
            return Ok(format!("Restored {}", entry.path));
        }
        run_git(&self.repo_root, &["restore", "--", &entry.path])?;
        self.refresh();
        Ok(format!("Restored {}", entry.path))
    }

    pub fn commit(&mut self, message: &str) -> Result<String, String> {
        let msg = message.trim();
        if msg.is_empty() {
            return Err("Commit message cannot be empty".to_string());
        }
        run_git(&self.repo_root, &["commit", "-m", msg])?;
        self.refresh();
        let summary = msg.lines().next().unwrap_or(msg);
        Ok(format!("Committed: {}", summary))
    }
}

fn run_git(root: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git failed: {}", e))?;

    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let fallback = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if !err.is_empty() { err } else { fallback })
    }
}
