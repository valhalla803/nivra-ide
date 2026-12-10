use super::Editor;
use crate::history::{EditKind, EditOp};
use crate::search::SearchMatch;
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

    pub fn delete_word_backward(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        if self.delete_selection() {
            return;
        }
        let end = self.cursor_char_idx();
        if end == 0 {
            return;
        }

        if self.cursor_col == 0 {
            let mut del_start = end - 1;
            if del_start > 0
                && self.buffer.char(del_start) == '\n'
                && self.buffer.char(del_start - 1) == '\r'
            {
                del_start -= 1;
            }
            let new_pos = (self.cursor_row - 1, self.line_len(self.cursor_row - 1));
            self.remove_range(del_start, end, new_pos);
            return;
        }

        let line_start = self.buffer.line_to_char(self.cursor_row);
        let mut start = end;

        while start > line_start && self.buffer.char(start - 1).is_whitespace() {
            start -= 1;
        }

        if start > line_start {
            let is_word = |c: char| c.is_alphanumeric() || c == '_';
            if is_word(self.buffer.char(start - 1)) {
                while start > line_start && is_word(self.buffer.char(start - 1)) {
                    start -= 1;
                }
            } else {
                while start > line_start
                    && !self.buffer.char(start - 1).is_whitespace()
                    && !is_word(self.buffer.char(start - 1))
                {
                    start -= 1;
                }
            }
        }

        let new_pos = self.char_idx_to_pos(start);
        self.remove_range(start, end, new_pos);
    }

    pub fn delete_word_forward(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        if self.delete_selection() {
            return;
        }
        let start = self.cursor_char_idx();
        let total = self.buffer.len_chars();
        if start >= total {
            return;
        }

        let line_len = self.line_len(self.cursor_row);
        if self.cursor_col >= line_len {
            self.delete_forward();
            return;
        }

        let line_end = self.buffer.line_to_char(self.cursor_row) + line_len;
        let mut end = start;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';

        while end < line_end && self.buffer.char(end).is_whitespace() {
            end += 1;
        }
        if end < line_end {
            if is_word(self.buffer.char(end)) {
                while end < line_end && is_word(self.buffer.char(end)) {
                    end += 1;
                }
            } else {
                while end < line_end
                    && !self.buffer.char(end).is_whitespace()
                    && !is_word(self.buffer.char(end))
                {
                    end += 1;
                }
            }
        }
        self.remove_range(start, end, (self.cursor_row, self.cursor_col));
    }

    pub fn indent_selection(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let indent_str = " ".repeat(smart_edit::INDENT_SIZE);
        if let Some(((sr, sc), (er, ec))) = self.selection_range() {
            if sr != er {
                let end_row = if ec == 0 { er - 1 } else { er };
                let old_anchor = self.selection_anchor;
                let old_cursor = (self.cursor_row, self.cursor_col);
                self.history.begin_group();
                for row in (sr..=end_row).rev() {
                    let line_start = self.buffer.line_to_char(row);
                    let cur_before = (self.cursor_row, self.cursor_col);
                    let new_cur = if row == self.cursor_row {
                        (self.cursor_row, self.cursor_col + smart_edit::INDENT_SIZE)
                    } else {
                        cur_before
                    };
                    self.insert_raw_at(line_start, &indent_str, cur_before, new_cur);
                }
                self.history.end_group();
                self.selection_anchor = old_anchor.map(|(r, c)| {
                    if r >= sr && r <= end_row {
                        (r, c + smart_edit::INDENT_SIZE)
                    } else {
                        (r, c)
                    }
                });
                let _ = (sc, old_cursor);
                return;
            }
        }
        self.insert_str(&indent_str);
    }

    pub fn outdent_selection(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let (start_row, end_row) = match self.selection_range() {
            Some(((sr, _), (er, ec))) => {
                let end_r = if er > sr && ec == 0 { er - 1 } else { er };
                (sr, end_r)
            }
            None => (self.cursor_row, self.cursor_row),
        };

        let old_anchor = self.selection_anchor;
        self.history.begin_group();
        let mut anchor_shift = 0usize;
        let anchor_row = old_anchor.map(|(r, _)| r);

        for row in (start_row..=end_row).rev() {
            let line = self.buffer.line(row).to_string();
            let remove_len = if line.starts_with('\t') {
                1
            } else {
                line.chars()
                    .take(smart_edit::INDENT_SIZE)
                    .take_while(|&c| c == ' ')
                    .count()
            };
            if remove_len == 0 {
                continue;
            }
            let line_start = self.buffer.line_to_char(row);
            let new_col = if row == self.cursor_row {
                self.cursor_col.saturating_sub(remove_len)
            } else {
                self.cursor_col
            };
            if anchor_row == Some(row) {
                anchor_shift = remove_len;
            }
            self.remove_range(line_start, line_start + remove_len, (self.cursor_row, new_col));
        }

        self.history.end_group();
        self.selection_anchor = old_anchor.map(|(r, c)| (r, c.saturating_sub(anchor_shift)));
    }

    pub fn delete_line(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.selection_anchor = None;
        let total_lines = self.buffer.len_lines();
        let start = self.buffer.line_to_char(self.cursor_row);
        let end = if self.cursor_row + 1 < total_lines {
            self.buffer.line_to_char(self.cursor_row + 1)
        } else {
            self.buffer.len_chars()
        };

        if self.cursor_row + 1 == total_lines && self.cursor_row > 0 {
            let mut del_start = start - 1;
            if del_start > 0 && self.buffer.char(del_start - 1) == '\r' {
                del_start -= 1;
            }
            self.remove_range(del_start, end, (self.cursor_row - 1, 0));
        } else if start < end {
            self.remove_range(start, end, (self.cursor_row, 0));
        }
    }

    pub fn undo(&mut self) -> bool {
        let ops = self.history.pop_undo_group();
        if ops.is_empty() {
            return false;
        }
        self.follow_cursor = true;
        self.desired_col = None;
        self.selection_anchor = None;

        for op in &ops {
            match op.kind {
                EditKind::Insert => {
                    let end = op.idx + op.text.chars().count();
                    if end <= self.buffer.len_chars() {
                        self.buffer.remove(op.idx..end);
                    }
                }
                EditKind::Delete => {
                    let idx = op.idx.min(self.buffer.len_chars());
                    self.buffer.insert(idx, &op.text);
                }
            }
            (self.cursor_row, self.cursor_col) = op.cursor_before;
        }

        self.is_dirty = !self.history.is_at_saved();
        true
    }

    pub fn redo(&mut self) -> bool {
        let ops = self.history.pop_redo_group();
        if ops.is_empty() {
            return false;
        }
        self.follow_cursor = true;
        self.desired_col = None;
        self.selection_anchor = None;

        for op in &ops {
            match op.kind {
                EditKind::Insert => {
                    let idx = op.idx.min(self.buffer.len_chars());
                    self.buffer.insert(idx, &op.text);
                }
                EditKind::Delete => {
                    let end = op.idx + op.text.chars().count();
                    if end <= self.buffer.len_chars() {
                        self.buffer.remove(op.idx..end);
                    }
                }
            }
            (self.cursor_row, self.cursor_col) = op.cursor_after;
        }

        self.is_dirty = !self.history.is_at_saved();
        true
    }

    pub fn replace_range(&mut self, start: usize, end: usize, replacement: &str) {
        let len = self.buffer.len_chars();
        if start > end || end > len {
            return;
        }
        self.follow_cursor = true;
        self.desired_col = None;
        self.history.begin_group();
        self.selection_anchor = None;
        let start_pos = self.char_idx_to_pos(start);
        self.remove_range(start, end, start_pos);
        self.jump_to(start_pos.0, start_pos.1);
        if !replacement.is_empty() {
            self.insert_str(replacement);
        }
        self.history.end_group();
    }

    pub fn replace_all(&mut self, matches: &[SearchMatch], replacement: &str) {
        if matches.is_empty() {
            return;
        }
        self.follow_cursor = true;
        self.desired_col = None;
        self.history.begin_group();
        self.selection_anchor = None;
        // Replace from bottom to top so earlier character offsets remain valid.
        for m in matches.iter().rev() {
            let len = self.buffer.len_chars();
            if m.start_char > m.end_char || m.end_char > len {
                continue;
            }
            let start_pos = self.char_idx_to_pos(m.start_char);
            self.remove_range(m.start_char, m.end_char, start_pos);
            self.jump_to(start_pos.0, start_pos.1);
            if !replacement.is_empty() {
                self.insert_str(replacement);
            }
        }
        self.history.end_group();
    }
}
