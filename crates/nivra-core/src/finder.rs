use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 64;

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "__pycache__",
    "dist",
    "build",
];

#[derive(Clone, Debug)]
pub struct FinderEntry {
    pub rel_path: String,
    pub abs_path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct FinderMatch {
    pub entry_idx: usize,
    pub score: i32,
    pub matched_indices: Vec<usize>,
}

pub struct QuickFinder {
    pub query: String,
    pub entries: Vec<FinderEntry>,
    pub matches: Vec<FinderMatch>,
    pub selected: usize,
    pub scroll_y: usize,
}

impl QuickFinder {
    pub fn new(root: &Path) -> Self {
        let mut entries = Vec::new();
        let mut visited = HashSet::new();
        if let Ok(canon) = fs::canonicalize(root) {
            visited.insert(canon);
        }
        collect_files(root, root, 0, &mut visited, &mut entries);
        entries.sort_by(|a, b| a.rel_path.to_lowercase().cmp(&b.rel_path.to_lowercase()));

        let mut finder = Self {
            query: String::new(),
            entries,
            matches: Vec::new(),
            selected: 0,
            scroll_y: 0,
        };
        finder.update_matches();
        finder
    }

    pub fn push_char(&mut self, c: char) {
        self.query.push(c);
        self.update_matches();
    }

    pub fn pop_char(&mut self) {
        if self.query.pop().is_some() {
            self.update_matches();
        }
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.matches.len() {
            self.selected += 1;
        }
    }

    pub fn adjust_scroll(&mut self, view_height: usize) {
        if view_height == 0 {
            return;
        }
        if self.selected < self.scroll_y {
            self.scroll_y = self.selected;
        } else if self.selected >= self.scroll_y + view_height {
            self.scroll_y = self.selected - view_height + 1;
        }
    }

    pub fn selected_path(&self) -> Option<PathBuf> {
        let m = self.matches.get(self.selected)?;
        Some(self.entries[m.entry_idx].abs_path.clone())
    }

    fn update_matches(&mut self) {
        self.matches.clear();

        if self.query.is_empty() {
            for idx in 0..self.entries.len() {
                self.matches.push(FinderMatch {
                    entry_idx: idx,
                    score: 0,
                    matched_indices: Vec::new(),
                });
            }
        } else {
            for (idx, entry) in self.entries.iter().enumerate() {
                if let Some((score, indices)) = fuzzy_score(&self.query, &entry.rel_path) {
                    self.matches.push(FinderMatch {
                        entry_idx: idx,
                        score,
                        matched_indices: indices,
                    });
                }
            }
            self.matches.sort_by(|a, b| b.score.cmp(&a.score));
        }

        self.selected = 0;
        self.scroll_y = 0;
    }
}

fn collect_files(
    root: &Path,
    dir: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
    out: &mut Vec<FinderEntry>,
) {
    if depth >= MAX_DEPTH {
        return;
    }

    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if path.is_dir() {
            if !IGNORED_DIRS.contains(&name.as_str()) {
                let Ok(canon) = fs::canonicalize(&path) else {
                    continue;
                };
                if visited.insert(canon) {
                    collect_files(root, &path, depth + 1, visited, out);
                }
            }
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(FinderEntry {
                rel_path: rel.to_string_lossy().to_string(),
                abs_path: path,
            });
        }
    }
}

fn fuzzy_score(query: &str, candidate: &str) -> Option<(i32, Vec<usize>)> {
    let q_chars: Vec<char> = query
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect();
    let c_chars: Vec<char> = candidate.chars().collect();

    let mut indices = Vec::with_capacity(q_chars.len());
    let mut qi = 0;
    let mut score: i32 = 0;
    let mut prev_match: Option<usize> = None;

    // Prefer matches inside the filename over earlier directory segments.
    let file_name_start = candidate
        .rfind(['/', '\\'])
        .map(|pos| candidate[..=pos].chars().count())
        .unwrap_or(0);

    for (ci, &orig_ch) in c_chars.iter().enumerate() {
        let ch = orig_ch.to_lowercase().next().unwrap_or(orig_ch);
        if qi < q_chars.len() && ch == q_chars[qi] {
            score += 10;

            if let Some(prev) = prev_match {
                if ci == prev + 1 {
                    score += 15;
                }
            }

            if ci == 0 || matches!(c_chars[ci - 1], '/' | '\\' | '_' | '-' | '.') {
                score += 12;
            }

            if ci >= file_name_start {
                score += 8;
            }

            indices.push(ci);
            prev_match = Some(ci);
            qi += 1;
        }
    }

    if qi == q_chars.len() {
        score -= (c_chars.len() as i32) / 4;
        Some((score, indices))
    } else {
        None
    }
}
