use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "__pycache__",
    "dist",
    "build",
];

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_RESULTS: usize = 500;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug)]
pub struct ProjectMatch {
    pub path: PathBuf,
    pub rel_path: String,
    pub row: usize,
    pub col: usize,
    pub match_len: usize,
    pub preview: String,
    pub preview_match_col: usize,
}

pub struct ProjectSearch {
    pub query: String,
    pub case_sensitive: bool,
    pub results: Vec<ProjectMatch>,
    pub file_count: usize,
    pub truncated: bool,
    pub selected: usize,
    pub scroll_y: usize,
    pub follow_selected: bool,
}

impl ProjectSearch {
    pub fn new() -> Self {
        Self {
            query: String::new(),
            case_sensitive: false,
            results: Vec::new(),
            file_count: 0,
            truncated: false,
            selected: 0,
            scroll_y: 0,
            follow_selected: true,
        }
    }

    pub fn search(&mut self, root: &Path) {
        self.results.clear();
        self.file_count = 0;
        self.truncated = false;
        self.selected = 0;
        self.scroll_y = 0;
        self.follow_selected = true;

        if self.query.is_empty() {
            return;
        }

        let mut visited_dirs = HashSet::new();
        if let Ok(canon) = fs::canonicalize(root) {
            visited_dirs.insert(canon);
        }

        let mut matched_files = HashSet::new();
        search_dir(
            root,
            root,
            0,
            &mut visited_dirs,
            &self.query,
            self.case_sensitive,
            &mut self.results,
            &mut matched_files,
            &mut self.truncated,
        );
        self.file_count = matched_files.len();
    }

    pub fn move_up(&mut self) {
        self.follow_selected = true;
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        self.follow_selected = true;
        if self.selected + 1 < self.results.len() {
            self.selected += 1;
        }
    }

    pub fn scroll_lines(&mut self, delta: isize) {
        self.follow_selected = false;
        let max_scroll = self.results.len().saturating_sub(1);
        if delta < 0 {
            self.scroll_y = self.scroll_y.saturating_sub(delta.unsigned_abs());
        } else {
            self.scroll_y = (self.scroll_y + delta as usize).min(max_scroll);
        }
    }

    pub fn adjust_scroll(&mut self, view_height: usize) {
        if view_height == 0 {
            return;
        }
        let max_scroll = self.results.len().saturating_sub(1);
        if self.scroll_y > max_scroll {
            self.scroll_y = max_scroll;
        }
        if !self.follow_selected {
            return;
        }
        if self.selected < self.scroll_y {
            self.scroll_y = self.selected;
        } else if self.selected >= self.scroll_y + view_height {
            self.scroll_y = self.selected - view_height + 1;
        }
    }

    pub fn selected_match(&self) -> Option<&ProjectMatch> {
        self.results.get(self.selected)
    }
}

#[allow(clippy::too_many_arguments)]
fn search_dir(
    root: &Path,
    dir: &Path,
    depth: usize,
    visited_dirs: &mut HashSet<PathBuf>,
    query: &str,
    case_sensitive: bool,
    out: &mut Vec<ProjectMatch>,
    matched_files: &mut HashSet<PathBuf>,
    truncated: &mut bool,
) {
    if out.len() >= MAX_RESULTS {
        *truncated = true;
        return;
    }
    if depth >= MAX_DEPTH {
        return;
    }

    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    let mut entries: Vec<_> = read_dir.flatten().collect();
    entries.sort_by(|a, b| {
        a.file_name()
            .to_string_lossy()
            .to_lowercase()
            .cmp(&b.file_name().to_string_lossy().to_lowercase())
    });

    for entry in entries {
        if out.len() >= MAX_RESULTS {
            *truncated = true;
            break;
        }

        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if path.is_dir() {
            if !IGNORED_DIRS.contains(&name.as_str()) {
                let Ok(canon) = fs::canonicalize(&path) else {
                    continue;
                };
                if visited_dirs.insert(canon) {
                    search_dir(
                        root,
                        &path,
                        depth + 1,
                        visited_dirs,
                        query,
                        case_sensitive,
                        out,
                        matched_files,
                        truncated,
                    );
                }
            }
            continue;
        }

        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
            continue;
        }

        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };

        let rel_path = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();

        search_file(
            &path,
            &rel_path,
            &content,
            query,
            case_sensitive,
            out,
            matched_files,
            truncated,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn search_file(
    path: &Path,
    rel_path: &str,
    content: &str,
    query: &str,
    case_sensitive: bool,
    out: &mut Vec<ProjectMatch>,
    matched_files: &mut HashSet<PathBuf>,
    truncated: &mut bool,
) {
    if query.contains('\n') || query.contains('\r') {
        let norm_query = query.replace("\r\n", "\n").replace('\r', "\n");
        let norm_content = content.replace("\r\n", "\n").replace('\r', "\n");
        let hay = if case_sensitive {
            norm_content.clone()
        } else {
            norm_content.to_lowercase()
        };
        let needle = if case_sensitive {
            norm_query
        } else {
            norm_query.to_lowercase()
        };
        if needle.is_empty() {
            return;
        }
        let first_line_len = needle.split('\n').next().unwrap_or("").chars().count();
        let mut offset = 0usize;
        while offset <= hay.len() {
            if out.len() >= MAX_RESULTS {
                *truncated = true;
                break;
            }
            let Some(rel) = hay[offset..].find(&needle) else {
                break;
            };
            let pos = offset + rel;
            let before = &norm_content[..pos.min(norm_content.len())];
            let row = before.matches('\n').count();
            let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
            let line_end = norm_content[line_start..]
                .find('\n')
                .map(|i| line_start + i)
                .unwrap_or(norm_content.len());
            let line_str = &norm_content[line_start..line_end];
            let col = norm_content[line_start..pos.min(norm_content.len())]
                .chars()
                .count();
            let leading_ws = line_str.chars().take_while(|c| c.is_whitespace()).count();
            let trimmed_preview: String = line_str.chars().skip(leading_ws).collect();
            let clipped = leading_ws.saturating_sub(col);

            matched_files.insert(path.to_path_buf());
            out.push(ProjectMatch {
                path: path.to_path_buf(),
                rel_path: rel_path.to_string(),
                row,
                col,
                match_len: first_line_len.saturating_sub(clipped),
                preview: trimmed_preview,
                preview_match_col: col.saturating_sub(leading_ws),
            });
            offset = (pos + needle.len()).max(pos + 1);
        }
        return;
    }

    let query_chars: Vec<char> = query.chars().collect();
    let q_len = query_chars.len();
    if q_len == 0 {
        return;
    }

    for (row, line) in content.lines().enumerate() {
        if out.len() >= MAX_RESULTS {
            *truncated = true;
            break;
        }

        let chars: Vec<char> = line.chars().collect();
        if chars.len() < q_len {
            continue;
        }

        let leading_ws = chars.iter().take_while(|c| c.is_whitespace()).count();
        let trimmed_preview: String = chars[leading_ws..].iter().collect();

        let mut col = 0;
        while col + q_len <= chars.len() {
            let is_match = (0..q_len).all(|i| {
                let lc = chars[col + i];
                if case_sensitive {
                    lc == query_chars[i]
                } else {
                    lc.to_lowercase().eq(query_chars[i].to_lowercase())
                }
            });

            if is_match {
                let clipped = leading_ws.saturating_sub(col);
                matched_files.insert(path.to_path_buf());
                out.push(ProjectMatch {
                    path: path.to_path_buf(),
                    rel_path: rel_path.to_string(),
                    row,
                    col,
                    match_len: q_len.saturating_sub(clipped),
                    preview: trimmed_preview.clone(),
                    preview_match_col: col.saturating_sub(leading_ws),
                });
                if out.len() >= MAX_RESULTS {
                    *truncated = true;
                    break;
                }
                col += q_len;
            } else {
                col += 1;
            }
        }
    }
}
