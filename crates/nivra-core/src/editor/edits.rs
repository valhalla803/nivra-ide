use super::Editor;
use crate::history::{EditKind, EditOp};
use crate::smart_edit;

impl Editor {
    pub fn delete_selection(&mut self) -> bool {
        let Some(((sr, sc), (er, ec))) = self.selection_range() else {
            self.selection_anchor = None;
            return false;
        };

        let start = self.pos_to_char_idx(sr, sc);
        let end = self.pos_to_char_idx(er, ec);
        self.remove_range(start, end, (sr, sc));
        self.selection_anchor = None;
        true
    }

    pub(super) fn remove_range(&mut self, start: usize, end: usize, cursor_after: (usize, usize)) {
        if start >= end {
            return;
        }
        let cursor_before = (self.cursor_row, self.cursor_col);
        let removed = self.buffer.slice(start..end).to_string();
        self.buffer.remove(start..end);
        (self.cursor_row, self.cursor_col) = cursor_after;
        let max_scroll = self.buffer.len_lines().saturating_sub(1);
        if self.scroll_y > max_scroll {
            self.scroll_y = max_scroll;
        }

        self.history.push(EditOp {
            kind: EditKind::Delete,
            idx: start,
            text: removed,
            cursor_before,
            cursor_after,
            group: 0,
        });
        self.is_dirty = !self.history.is_at_saved();
    }

    pub(super) fn insert_raw(&mut self, text: &str, cursor_after: (usize, usize)) {
        let cursor_before = (self.cursor_row, self.cursor_col);
        let idx = self.cursor_char_idx();
        self.insert_raw_at(idx, text, cursor_before, cursor_after);
    }

    pub(super) fn insert_raw_at(
        &mut self,
        idx: usize,
        text: &str,
        cursor_before: (usize, usize),
        cursor_after: (usize, usize),
    ) {
        if text.is_empty() {
            return;
        }
        let safe_idx = idx.min(self.buffer.len_chars());
        self.buffer.insert(safe_idx, text);
        (self.cursor_row, self.cursor_col) = cursor_after;

        self.history.push(EditOp {
            kind: EditKind::Insert,
            idx: safe_idx,
            text: text.to_string(),
            cursor_before,
            cursor_after,
            group: 0,
        });
        self.is_dirty = !self.history.is_at_saved();
    }

    pub fn insert_str(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.follow_cursor = true;
        self.desired_col = None;
        self.history.begin_group();
        self.delete_selection();
        let mut row = self.cursor_row;
        let mut col = self.cursor_col;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\r' {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row += 1;
                col = 0;
            } else if c == '\n' {
                row += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        self.insert_raw(text, (row, col));
        self.history.end_group();
    }

    pub fn type_char(&mut self, c: char) {
        if c == '\n' || c == '\r' {
            self.insert_newline();
            return;
        }

        self.follow_cursor = true;
        self.desired_col = None;

        // Wrap the current selection when typing an opening bracket or quote.
        if let Some(selected) = self.selected_text() {
            self.history.begin_group();
            if let Some(close) = smart_edit::closing_pair(c) {
                self.delete_selection();
                let wrapped = format!("{}{}{}", c, selected, close);
                self.insert_str(&wrapped);
                self.history.end_group();
                return;
            }
            self.delete_selection();
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            self.insert_raw(s, (self.cursor_row, self.cursor_col + 1));
            self.history.end_group();
            return;
        }

        // Clear any zero-width anchor so typing never self-selects the new character.
        self.selection_anchor = None;

        let idx = self.cursor_char_idx();
        let prev = if idx > 0 {
            Some(self.buffer.char(idx - 1))
        } else {
            None
        };
        let next = if idx < self.buffer.len_chars() {
            Some(self.buffer.char(idx))
        } else {
            None
        };

        // Step over an already-inserted closing character instead of duplicating it.
        // For symmetric quotes (", ', `), only step over when an odd number of that quote
        // appears before the cursor on the current line (i.e. closing an open quote).
        if smart_edit::is_closing_char(c) && next == Some(c) {
            let should_step_over = if matches!(c, '"' | '\'' | '`') {
                let line = self.buffer.line(self.cursor_row).to_string();
                let count_before = line
                    .chars()
                    .take(self.cursor_col)
                    .filter(|&ch| ch == c)
                    .count();
                count_before % 2 == 1
            } else {
                true
            };
            if should_step_over {
                self.cursor_col += 1;
                return;
            }
        }

        if let Some(close) = smart_edit::closing_pair(c) {
            if smart_edit::should_auto_close(c, prev, next) {
                let pair = format!("{}{}", c, close);
                self.insert_raw(&pair, (self.cursor_row, self.cursor_col + 1));
                return;
            }
        }

        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        self.insert_raw(s, (self.cursor_row, self.cursor_col + 1));
    }

    pub fn insert_newline(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.history.begin_group();
        self.delete_selection();

        let idx = self.cursor_char_idx();
        let prev = if idx > 0 {
            Some(self.buffer.char(idx - 1))
        } else {
            None
        };
        let next = if idx < self.buffer.len_chars() {
            Some(self.buffer.char(idx))
        } else {
            None
        };

        let line_str = self.buffer.line(self.cursor_row).to_string();
        let before_cursor: String = line_str.chars().take(self.cursor_col).collect();
        let base_indent = smart_edit::leading_whitespace(&before_cursor);
        let extra = if base_indent.starts_with('\t') {
            "\t".to_string()
        } else {
            " ".repeat(smart_edit::INDENT_SIZE)
        };
        let nl = self.line_ending;

        if smart_edit::is_between_brackets(prev, next) {
            let inner_indent = format!("{}{}", base_indent, extra);
            let text = format!("{}{}{}{}", nl, inner_indent, nl, base_indent);
            let target = (self.cursor_row + 1, inner_indent.chars().count());
            self.insert_raw(&text, target);
            self.history.end_group();
            return;
        }

        let new_indent = if smart_edit::should_increase_indent(&before_cursor) {
            format!("{}{}", base_indent, extra)
        } else {
            base_indent
        };

        let text = format!("{}{}", nl, new_indent);
        let target = (self.cursor_row + 1, new_indent.chars().count());
        self.insert_raw(&text, target);
        self.history.end_group();
    }

    pub fn backspace(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        if self.delete_selection() {
            return;
        }
        if self.cursor_col == 0 && self.cursor_row == 0 {
            return;
        }

        let idx = self.cursor_char_idx();

        // Remove both characters when backspacing inside an empty pair like () or "".
        if idx > 0 && idx < self.buffer.len_chars() {
            let prev = self.buffer.char(idx - 1);
            let next = self.buffer.char(idx);
            if smart_edit::is_matching_pair(prev, next) && self.cursor_col > 0 {
                self.remove_range(idx - 1, idx + 1, (self.cursor_row, self.cursor_col - 1));
                return;
            }
        }

        if self.cursor_col > 0 {
            self.remove_range(idx - 1, idx, (self.cursor_row, self.cursor_col - 1));
        } else {
            let mut del_start = idx - 1;
            if del_start > 0
                && self.buffer.char(del_start) == '\n'
                && self.buffer.char(del_start - 1) == '\r'
            {
                del_start -= 1;
            }
            let new_pos = (self.cursor_row - 1, self.line_len(self.cursor_row - 1));
            self.remove_range(del_start, idx, new_pos);
        }
    }

    pub fn delete_forward(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        if self.delete_selection() {
            return;
        }
        let idx = self.cursor_char_idx();
        let total = self.buffer.len_chars();
        if idx >= total {
            return;
        }
        let mut del_end = idx + 1;
        if self.buffer.char(idx) == '\r'
            && del_end < total
            && self.buffer.char(del_end) == '\n'
        {
            del_end += 1;
        }
        self.remove_range(idx, del_end, (self.cursor_row, self.cursor_col));
    }
}
