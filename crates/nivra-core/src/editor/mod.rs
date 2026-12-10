mod editing_ops;
mod edits;
mod navigation;
mod transforms;

use crate::history::History;
use crate::syntax::{HighlightSpan, SyntaxHighlighter};
use ropey::Rope;
use std::fs;
use std::io;
use std::path::PathBuf;

pub struct Editor {
    pub buffer: Rope,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub selection_anchor: Option<(usize, usize)>,
    pub scroll_y: usize,
    pub scroll_x: usize,
    pub file_path: Option<PathBuf>,
    pub is_dirty: bool,
    pub language: String,
    pub highlighted_lines: Vec<Vec<HighlightSpan>>,
    pub follow_cursor: bool,
    pub desired_col: Option<usize>,
    pub line_ending: &'static str,
    history: History,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            buffer: Rope::new(),
            cursor_row: 0,
            cursor_col: 0,
            selection_anchor: None,
            scroll_y: 0,
            scroll_x: 0,
            file_path: None,
            is_dirty: false,
            language: "Plain Text".to_string(),
            highlighted_lines: Vec::new(),
            follow_cursor: true,
            desired_col: None,
            line_ending: "\n",
            history: History::new(),
        }
    }

    pub fn open(path: PathBuf, highlighter: &SyntaxHighlighter) -> io::Result<Self> {
        let mut editor = Self::new();
        let content = if path.exists() {
            fs::read_to_string(&path)?
        } else {
            String::new()
        };
        if content.contains("\r\n") {
            editor.line_ending = "\r\n";
        }
        editor.buffer = Rope::from_str(&content);
        editor.file_path = Some(path);
        editor.refresh_highlights(highlighter);
        Ok(editor)
    }

    pub fn is_empty_untitled(&self) -> bool {
        self.file_path.is_none() && !self.is_dirty && self.buffer.len_chars() == 0
    }

    pub fn display_name(&self) -> String {
        self.file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "[No Name]".to_string())
    }

    pub fn save(&mut self) -> io::Result<()> {
        if let Some(ref path) = self.file_path {
            fs::write(path, self.buffer.to_string())?;
            self.history.mark_saved();
            self.is_dirty = false;
        }
        Ok(())
    }

    pub fn save_as(&mut self, path: PathBuf, highlighter: &SyntaxHighlighter) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(&path, self.buffer.to_string())?;
        self.file_path = Some(path);
        self.history.mark_saved();
        self.is_dirty = false;
        self.refresh_highlights(highlighter);
        Ok(())
    }

    pub fn refresh_highlights(&mut self, highlighter: &SyntaxHighlighter) {
        let (lang, lines) = highlighter.highlight(&self.buffer, self.file_path.as_deref());
        self.language = lang;
        self.highlighted_lines = lines;
    }

    pub fn adjust_scroll(&mut self, view_height: usize, view_width: usize) {
        let max_scroll_y = self.buffer.len_lines().saturating_sub(1);
        if self.scroll_y > max_scroll_y {
            self.scroll_y = max_scroll_y;
        }
        if !self.follow_cursor {
            return;
        }
        if view_height == 0 || view_width == 0 {
            return;
        }
        if self.cursor_row < self.scroll_y {
            self.scroll_y = self.cursor_row;
        } else if self.cursor_row >= self.scroll_y + view_height {
            self.scroll_y = self.cursor_row - view_height + 1;
        }
    }

    pub fn line_len(&self, row: usize) -> usize {
        if row >= self.buffer.len_lines() {
            return 0;
        }
        let line = self.buffer.line(row);
        let mut len = line.len_chars();
        if len > 0 && line.char(len - 1) == '\n' {
            len -= 1;
            if len > 0 && line.char(len - 1) == '\r' {
                len -= 1;
            }
        } else if len > 0 && line.char(len - 1) == '\r' {
            len -= 1;
        }
        len
    }

    pub(super) fn pos_to_char_idx(&self, row: usize, col: usize) -> usize {
        let max_row = self.buffer.len_lines().saturating_sub(1);
        let r = row.min(max_row);
        let c = col.min(self.line_len(r));
        self.buffer.line_to_char(r) + c
    }

    pub(super) fn cursor_char_idx(&self) -> usize {
        self.pos_to_char_idx(self.cursor_row, self.cursor_col)
    }

    pub(super) fn char_idx_to_pos(&self, idx: usize) -> (usize, usize) {
        let clamped = idx.min(self.buffer.len_chars());
        let row = self.buffer.char_to_line(clamped);
        let col = clamped - self.buffer.line_to_char(row);
        (row, col)
    }

    pub fn selection_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let anchor = self.selection_anchor?;
        let cursor = (self.cursor_row, self.cursor_col);
        if anchor == cursor {
            return None;
        }
        if anchor < cursor {
            Some((anchor, cursor))
        } else {
            Some((cursor, anchor))
        }
    }

    pub fn select_all(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let last_row = self.buffer.len_lines().saturating_sub(1);
        let last_col = self.line_len(last_row);
        if last_row == 0 && last_col == 0 {
            self.selection_anchor = None;
        } else {
            self.selection_anchor = Some((0, 0));
        }
        self.cursor_row = last_row;
        self.cursor_col = last_col;
    }

    pub fn selected_text(&self) -> Option<String> {
        let ((sr, sc), (er, ec)) = self.selection_range()?;
        let start = self.pos_to_char_idx(sr, sc);
        let end = self.pos_to_char_idx(er, ec);
        Some(self.buffer.slice(start..end).to_string())
    }

    pub fn copy(&self) -> Option<String> {
        if let Some(text) = self.selected_text() {
            return Some(text);
        }
        if self.buffer.len_chars() == 0 {
            return None;
        }
        Some(self.buffer.line(self.cursor_row).to_string())
    }

    pub fn cut(&mut self) -> Option<String> {
        self.follow_cursor = true;
        self.desired_col = None;
        if let Some(text) = self.selected_text() {
            self.delete_selection();
            return Some(text);
        }
        if self.buffer.len_chars() == 0 {
            return None;
        }
        let line = self.buffer.line(self.cursor_row).to_string();
        self.delete_line();
        Some(line)
    }

    pub fn paste(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.follow_cursor = true;
        self.desired_col = None;
        self.history.begin_group();
        self.delete_selection();
        let normalized = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\n', self.line_ending);
        self.insert_str(&normalized);
        self.history.end_group();
    }
}
