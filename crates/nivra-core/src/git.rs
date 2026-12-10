use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct GitEntry {
    pub path: String,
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
    pub is_repo: bool,
    pub branch: Option<String>,
    pub entries: Vec<GitEntry>,
}

impl GitState {
    pub fn new(root: PathBuf) -> Self {
        let mut state = Self {
            root,
            is_repo: false,
            branch: None,
            entries: Vec::new(),
        };
        state.refresh();
        state
    }

    pub fn refresh(&mut self) {
        let Ok(branch_out) = Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .current_dir(&self.root)
            .output()
        else {
            self.is_repo = false;
            self.branch = None;
            self.entries.clear();
            return;
        };

        if !branch_out.status.success() {
            self.is_repo = false;
            self.branch = None;
            self.entries.clear();
            return;
        }

        self.is_repo = true;
        let b = String::from_utf8_lossy(&branch_out.stdout)
            .trim()
            .to_string();
        self.branch = if b.is_empty() { None } else { Some(b) };

        let Ok(status_out) = Command::new("git")
            .args(["status", "--porcelain=v1", "-uall"])
            .current_dir(&self.root)
            .output()
        else {
            self.entries.clear();
            return;
        };

        let stdout = String::from_utf8_lossy(&status_out.stdout);
        self.entries = stdout
            .lines()
            .filter_map(|line| {
                if line.len() < 4 {
                    return None;
                }
                let mut chars = line.chars();
                let x = chars.next()?;
                let y = chars.next()?;
                let raw_path = line[3..].trim();
                let path = raw_path
                    .split(" -> ")
                    .last()
                    .unwrap_or(raw_path)
                    .trim_matches('"')
                    .to_string();
                Some(GitEntry {
                    path,
                    index_status: x,
                    worktree_status: y,
                })
            })
            .collect();
    }

    pub fn full_path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn toggle_stage(&mut self, entry: &GitEntry) -> Result<String, String> {
        let (args, msg) = if entry.has_unstaged() || entry.is_untracked() {
            (
                vec!["add", "--", entry.path.as_str()],
                format!("Staged {}", entry.path),
            )
        } else {
            (
                vec!["restore", "--staged", "--", entry.path.as_str()],
                format!("Unstaged {}", entry.path),
            )
        };
        run_git(&self.root, &args)?;
        self.refresh();
        Ok(msg)
    }

    pub fn stage_all(&mut self) -> Result<String, String> {
        run_git(&self.root, &["add", "-A"])?;
        self.refresh();
        Ok("Staged all changes".to_string())
    }

    pub fn restore_file(&mut self, entry: &GitEntry) -> Result<String, String> {
        if entry.is_untracked() {
            return Err("Untracked file: delete from Explorer instead".to_string());
        }
        run_git(&self.root, &["restore", "--", &entry.path])?;
        self.refresh();
        Ok(format!("Restored {}", entry.path))
    }

    pub fn commit(&mut self, message: &str) -> Result<String, String> {
        let msg = message.trim();
        if msg.is_empty() {
            return Err("Commit message cannot be empty".to_string());
        }
        run_git(&self.root, &["commit", "-m", msg])?;
        self.refresh();
        Ok(format!("Committed: {}", msg))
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
