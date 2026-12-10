use crate::editor::Editor;
use crate::syntax::SyntaxHighlighter;
use std::io;
use std::path::{Component, Path, PathBuf};

pub struct Workspace {
    pub buffers: Vec<Editor>,
    pub active: usize,
    highlighter: SyntaxHighlighter,
}

impl Workspace {
    pub fn new(initial_file: Option<PathBuf>) -> io::Result<Self> {
        let highlighter = SyntaxHighlighter::new();
        let editor = match initial_file {
            Some(path) => Editor::open(path, &highlighter)?,
            None => Editor::new(),
        };

        Ok(Self {
            buffers: vec![editor],
            active: 0,
            highlighter,
        })
    }

    pub fn active(&self) -> &Editor {
        &self.buffers[self.active]
    }

    pub fn active_mut(&mut self) -> &mut Editor {
        &mut self.buffers[self.active]
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.buffers.iter().any(|b| b.is_dirty)
    }

    pub fn active_is_dirty(&self) -> bool {
        self.buffers.get(self.active).is_some_and(|b| b.is_dirty)
    }

    pub fn tab_is_dirty(&self, idx: usize) -> bool {
        self.buffers.get(idx).is_some_and(|b| b.is_dirty)
    }

    pub fn save_active_as(&mut self, path: PathBuf) -> io::Result<()> {
        self.buffers[self.active].save_as(path, &self.highlighter)
    }

    pub fn edit_active<F>(&mut self, edit: F)
    where
        F: FnOnce(&mut Editor),
    {
        edit(&mut self.buffers[self.active]);
        self.buffers[self.active].refresh_highlights(&self.highlighter);
    }

    pub fn open_file(&mut self, path: PathBuf) -> io::Result<()> {
        let target = resolve_path(&path);

        // Focus the existing tab instead of opening a duplicate.
        if let Some(idx) = self.buffers.iter().position(|b| {
            b.file_path
                .as_ref()
                .map(|p| resolve_path(p) == target)
                .unwrap_or(false)
        }) {
            self.active = idx;
            return Ok(());
        }

        let editor = Editor::open(path, &self.highlighter)?;

        // Replace the lone empty untitled tab when opening the first real file.
        if self.buffers.len() == 1 && self.buffers[0].is_empty_untitled() {
            self.buffers[0] = editor;
            self.active = 0;
        } else {
            self.buffers.push(editor);
            self.active = self.buffers.len() - 1;
        }

        Ok(())
    }

    pub fn reload_file(&mut self, path: &Path) -> io::Result<bool> {
        let target = resolve_path(path);
        let Some(idx) = self.buffers.iter().position(|b| {
            b.file_path
                .as_ref()
                .map(|p| resolve_path(p) == target)
                .unwrap_or(false)
        }) else {
            return Ok(false);
        };

        let existing_path = self.buffers[idx]
            .file_path
            .clone()
            .unwrap_or_else(|| path.to_path_buf());
        let old_row = self.buffers[idx].cursor_row;
        let old_col = self.buffers[idx].cursor_col;

        let mut reloaded = Editor::open(existing_path, &self.highlighter)?;
        reloaded.jump_to(old_row, old_col);
        self.buffers[idx] = reloaded;
        Ok(true)
    }

    pub fn new_tab(&mut self) {
        self.buffers.push(Editor::new());
        self.active = self.buffers.len() - 1;
    }

    pub fn close_active_tab(&mut self) {
        if self.buffers.len() == 1 {
            self.buffers[0] = Editor::new();
            self.active = 0;
            return;
        }

        self.buffers.remove(self.active);
        if self.active >= self.buffers.len() {
            self.active = self.buffers.len() - 1;
        }
    }

    pub fn next_tab(&mut self) {
        if self.buffers.len() > 1 {
            self.active = (self.active + 1) % self.buffers.len();
        }
    }

    pub fn prev_tab(&mut self) {
        if self.buffers.len() > 1 {
            self.active = if self.active == 0 {
                self.buffers.len() - 1
            } else {
                self.active - 1
            };
        }
    }

    pub fn handle_path_renamed(&mut self, old_path: &Path, new_path: &Path) {
        let old_resolved = resolve_path(old_path);
        let new_resolved = resolve_path(new_path);
        for buf in &mut self.buffers {
            let Some(ref file_path) = buf.file_path else {
                continue;
            };
            let resolved = resolve_path(file_path);
            if let Ok(rel) = resolved.strip_prefix(&old_resolved) {
                let updated = if rel.as_os_str().is_empty() {
                    new_resolved.clone()
                } else {
                    new_resolved.join(rel)
                };
                buf.file_path = Some(updated);
                buf.refresh_highlights(&self.highlighter);
            }
        }
    }

    pub fn handle_path_deleted(&mut self, deleted_path: &Path) {
        let deleted_resolved = resolve_path(deleted_path);
        let mut removed_before_active = 0usize;

        let mut keep = Vec::with_capacity(self.buffers.len());
        for (idx, buf) in self.buffers.drain(..).enumerate() {
            let matches_deleted = buf
                .file_path
                .as_ref()
                .is_some_and(|p| resolve_path(p).starts_with(&deleted_resolved));
            if matches_deleted {
                if idx < self.active {
                    removed_before_active += 1;
                }
            } else {
                keep.push(buf);
            }
        }
        self.buffers = keep;

        if self.buffers.is_empty() {
            self.buffers.push(Editor::new());
            self.active = 0;
        } else {
            self.active = self
                .active
                .saturating_sub(removed_before_active)
                .min(self.buffers.len() - 1);
        }
    }

    pub fn save_all(&mut self) -> io::Result<()> {
        let (_, _, errors) = self.save_all_detailed();
        if let Some(first_err) = errors.into_iter().next() {
            return Err(io::Error::new(io::ErrorKind::Other, first_err));
        }
        Ok(())
    }

    pub fn save_all_detailed(&mut self) -> (usize, usize, Vec<String>) {
        let mut saved = 0usize;
        let mut skipped_untitled = 0usize;
        let mut errors = Vec::new();
        for buf in &mut self.buffers {
            if !buf.is_dirty {
                continue;
            }
            if buf.file_path.is_none() {
                skipped_untitled += 1;
                continue;
            }
            match buf.save() {
                Ok(()) => saved += 1,
                Err(e) => errors.push(format!("{}: {}", buf.display_name(), e)),
            }
        }
        (saved, skipped_untitled, errors)
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.buffers.len() {
            self.active = idx;
        }
    }

    pub fn close_tab(&mut self, idx: usize) {
        if idx >= self.buffers.len() {
            return;
        }
        if self.buffers.len() == 1 {
            self.buffers[0] = Editor::new();
            self.active = 0;
            return;
        }
        self.buffers.remove(idx);
        if self.active >= self.buffers.len() {
            self.active = self.buffers.len() - 1;
        } else if idx < self.active {
            self.active -= 1;
        }
    }

    pub fn set_syntax_theme(&mut self, theme_name: &str) {
        self.highlighter.set_theme(theme_name);
        for buf in &mut self.buffers {
            buf.refresh_highlights(&self.highlighter);
        }
    }
}

fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(canon) = path.canonicalize() {
        return canon;
    }
    let abs = if path.is_absolute() {
        normalize_components(path)
    } else {
        std::env::current_dir()
            .map(|cwd| normalize_components(&cwd.join(path)))
            .unwrap_or_else(|_| normalize_components(path))
    };

    // Walk up ancestors until one exists and canonicalize it, then re-attach missing tail.
    let mut tail = Vec::new();
    let mut cur = abs.as_path();
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(canon_parent) = parent.canonicalize() {
            let mut out = canon_parent;
            for part in tail.into_iter().rev() {
                out.push(part);
            }
            return out;
        }
        cur = parent;
    }
    abs
}

fn normalize_components(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}