use crate::editor::Editor;
use crate::syntax::SyntaxHighlighter;
use std::io;
use std::path::{Path, PathBuf};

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

    pub fn edit_active<F>(&mut self, edit: F)
    where
        F: FnOnce(&mut Editor),
    {
        edit(&mut self.buffers[self.active]);
        self.buffers[self.active].refresh_highlights(&self.highlighter);
    }

    pub fn open_file(&mut self, path: PathBuf) -> io::Result<()> {
        let target = path.canonicalize().unwrap_or_else(|_| path.clone());

        // Focus the existing tab instead of opening a duplicate.
        if let Some(idx) = self.buffers.iter().position(|b| {
            b.file_path
                .as_ref()
                .map(|p| p.canonicalize().unwrap_or_else(|_| p.clone()) == target)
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
        for buf in &mut self.buffers {
            let Some(ref file_path) = buf.file_path else {
                continue;
            };
            let resolved = resolve_path(file_path);
            if let Ok(rel) = resolved.strip_prefix(old_path) {
                let updated = if rel.as_os_str().is_empty() {
                    new_path.to_path_buf()
                } else {
                    new_path.join(rel)
                };
                buf.file_path = Some(updated);
                buf.refresh_highlights(&self.highlighter);
            }
        }
    }

    pub fn handle_path_deleted(&mut self, deleted_path: &Path) {
        let active_was_removed = self
            .buffers
            .get(self.active)
            .and_then(|b| b.file_path.as_ref())
            .is_some_and(|p| resolve_path(p).starts_with(deleted_path));

        self.buffers.retain(|buf| {
            buf.file_path
                .as_ref()
                .map(|p| !resolve_path(p).starts_with(deleted_path))
                .unwrap_or(true)
        });

        if self.buffers.is_empty() {
            self.buffers.push(Editor::new());
            self.active = 0;
        } else if active_was_removed || self.active >= self.buffers.len() {
            self.active = self.buffers.len() - 1;
        }
    }

    pub fn save_all(&mut self) -> io::Result<()> {
        for buf in &mut self.buffers {
            if buf.is_dirty && buf.file_path.is_some() {
                buf.save()?;
            }
        }
        Ok(())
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
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}