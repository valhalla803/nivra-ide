mod fs_ops;

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct TreeNode {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub depth: usize,
    pub is_expanded: bool,
}

pub struct FileExplorer {
    pub root: PathBuf,
    pub nodes: Vec<TreeNode>,
    pub selected: usize,
    pub scroll_y: usize,
    pub follow_selected: bool,
    pub visible: bool,
    pub show_hidden: bool,
    expanded: HashSet<PathBuf>,
}

impl FileExplorer {
    pub fn new(dir: PathBuf) -> io::Result<Self> {
        let root = fs::canonicalize(dir)?;
        let mut explorer = Self {
            root,
            nodes: Vec::new(),
            selected: 0,
            scroll_y: 0,
            follow_selected: true,
            visible: true,
            show_hidden: true,
            expanded: HashSet::new(),
        };
        explorer.rebuild()?;
        Ok(explorer)
    }

    pub fn rebuild(&mut self) -> io::Result<()> {
        let prev_path = self.nodes.get(self.selected).map(|n| n.path.clone());
        self.nodes.clear();
        self.collect_dir(&self.root.clone(), 0)?;

        let mut restored = false;
        if let Some(path) = prev_path {
            if let Some(idx) = self.nodes.iter().position(|n| n.path == path) {
                self.selected = idx;
                restored = true;
            }
        }
        if !restored {
            self.selected = self.selected.min(self.nodes.len().saturating_sub(1));
        }
        self.scroll_y = self.scroll_y.min(self.nodes.len().saturating_sub(1));
        Ok(())
    }

    fn collect_dir(&mut self, dir: &Path, depth: usize) -> io::Result<()> {
        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for entry in fs::read_dir(dir)?.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if !self.show_hidden && name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                dirs.push((name, path));
            } else {
                files.push((name, path));
            }
        }

        dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        for (name, path) in dirs {
            let is_expanded = self.expanded.contains(&path);
            self.nodes.push(TreeNode {
                name,
                path: path.clone(),
                is_dir: true,
                depth,
                is_expanded,
            });
            if is_expanded {
                let _ = self.collect_dir(&path, depth + 1);
            }
        }

        for (name, path) in files {
            self.nodes.push(TreeNode {
                name,
                path,
                is_dir: false,
                depth,
                is_expanded: false,
            });
        }

        Ok(())
    }

    pub fn target_dir(&self) -> PathBuf {
        match self.nodes.get(self.selected) {
            Some(node) if node.is_dir => node.path.clone(),
            Some(node) => node
                .path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.root.clone()),
            None => self.root.clone(),
        }
    }

    pub(super) fn expand_ancestors(&mut self, dir: &Path) {
        let mut cur = Some(dir);
        while let Some(path) = cur {
            self.expanded.insert(path.to_path_buf());
            if path == self.root {
                break;
            }
            cur = path.parent();
        }
    }

    pub(super) fn select_path(&mut self, path: &Path) {
        if let Some(idx) = self.nodes.iter().position(|n| n.path == path) {
            self.selected = idx;
            self.follow_selected = true;
        }
    }

    pub fn move_up(&mut self) {
        self.follow_selected = true;
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        self.follow_selected = true;
        if self.selected + 1 < self.nodes.len() {
            self.selected += 1;
        }
    }

    pub fn adjust_scroll(&mut self, view_height: usize) {
        if view_height == 0 {
            return;
        }
        let max_scroll = self.nodes.len().saturating_sub(1);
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

    pub fn toggle_or_open(&mut self) -> io::Result<Option<PathBuf>> {
        let Some(node) = self.nodes.get(self.selected).cloned() else {
            return Ok(None);
        };

        if node.is_dir {
            if self.expanded.contains(&node.path) {
                self.expanded.remove(&node.path);
            } else {
                self.expanded.insert(node.path);
            }
            self.rebuild()?;
            Ok(None)
        } else {
            Ok(Some(node.path))
        }
    }

    pub fn expand_selected(&mut self) -> io::Result<()> {
        self.follow_selected = true;
        if let Some(node) = self.nodes.get(self.selected).cloned() {
            if node.is_dir && !node.is_expanded {
                self.expanded.insert(node.path);
                self.rebuild()?;
            }
        }
        Ok(())
    }

    pub fn collapse_or_parent(&mut self) -> io::Result<()> {
        self.follow_selected = true;
        let Some(node) = self.nodes.get(self.selected).cloned() else {
            return Ok(());
        };

        if node.is_dir && node.is_expanded {
            self.expanded.remove(&node.path);
            self.rebuild()?;
            return Ok(());
        }

        if node.depth > 0 {
            for i in (0..self.selected).rev() {
                if self.nodes[i].depth == node.depth - 1 {
                    self.selected = i;
                    break;
                }
            }
        }
        Ok(())
    }

    pub fn selected_node(&self) -> Option<&TreeNode> {
        self.nodes.get(self.selected)
    }

    pub fn toggle_hidden(&mut self) -> io::Result<()> {
        self.show_hidden = !self.show_hidden;
        self.rebuild()
    }

    pub fn select_index(&mut self, idx: usize) {
        if idx < self.nodes.len() {
            self.selected = idx;
            self.follow_selected = true;
        }
    }

    pub fn scroll_lines(&mut self, delta: isize) {
        self.follow_selected = false;
        let max_scroll = self.nodes.len().saturating_sub(1);
        if delta < 0 {
            self.scroll_y = self.scroll_y.saturating_sub(delta.unsigned_abs());
        } else {
            self.scroll_y = (self.scroll_y + delta as usize).min(max_scroll);
        }
    }
}
