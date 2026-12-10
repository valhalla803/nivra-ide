use super::Editor;

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Editor {
    fn update_selection(&mut self, select: bool) {
        if select {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some((self.cursor_row, self.cursor_col));
            }
        } else {
            self.selection_anchor = None;
        }
    }

    pub fn move_up(&mut self, select: bool) {
        self.follow_cursor = true;
        let target_col = self.desired_col.unwrap_or(self.cursor_col);
        self.desired_col = Some(target_col);
        self.update_selection(select);
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.cursor_col = target_col.min(self.line_len(self.cursor_row));
        }
    }

    pub fn move_down(&mut self, select: bool) {
        self.follow_cursor = true;
        let target_col = self.desired_col.unwrap_or(self.cursor_col);
        self.desired_col = Some(target_col);
        self.update_selection(select);
        if self.cursor_row + 1 < self.buffer.len_lines() {
            self.cursor_row += 1;
            self.cursor_col = target_col.min(self.line_len(self.cursor_row));
        }
    }

    pub fn page_up(&mut self, amount: usize, select: bool) {
        self.follow_cursor = true;
        let target_col = self.desired_col.unwrap_or(self.cursor_col);
        self.desired_col = Some(target_col);
        self.update_selection(select);
        self.cursor_row = self.cursor_row.saturating_sub(amount);
        self.cursor_col = target_col.min(self.line_len(self.cursor_row));
    }

    pub fn page_down(&mut self, amount: usize, select: bool) {
        self.follow_cursor = true;
        let target_col = self.desired_col.unwrap_or(self.cursor_col);
        self.desired_col = Some(target_col);
        self.update_selection(select);
        let max_row = self.buffer.len_lines().saturating_sub(1);
        self.cursor_row = (self.cursor_row + amount).min(max_row);
        self.cursor_col = target_col.min(self.line_len(self.cursor_row));
    }

    pub fn move_left(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        if !select {
            if let Some((start, _)) = self.selection_range() {
                self.selection_anchor = None;
                (self.cursor_row, self.cursor_col) = start;
                return;
            }
        }
        self.update_selection(select);
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.cursor_col = self.line_len(self.cursor_row);
        }
    }

    pub fn move_right(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        if !select {
            if let Some((_, end)) = self.selection_range() {
                self.selection_anchor = None;
                (self.cursor_row, self.cursor_col) = end;
                return;
            }
        }
        self.update_selection(select);
        if self.cursor_col < self.line_len(self.cursor_row) {
            self.cursor_col += 1;
        } else if self.cursor_row + 1 < self.buffer.len_lines() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        }
    }

    pub fn move_word_left(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(select);

        if self.cursor_col == 0 {
            if self.cursor_row > 0 {
                self.cursor_row -= 1;
                self.cursor_col = self.line_len(self.cursor_row);
            }
            return;
        }

        let line_start = self.buffer.line_to_char(self.cursor_row);
        let mut pos = line_start + self.cursor_col;

        while pos > line_start && self.buffer.char(pos - 1).is_whitespace() {
            pos -= 1;
        }
        if pos > line_start {
            if is_word_char(self.buffer.char(pos - 1)) {
                while pos > line_start && is_word_char(self.buffer.char(pos - 1)) {
                    pos -= 1;
                }
            } else {
                while pos > line_start
                    && !self.buffer.char(pos - 1).is_whitespace()
                    && !is_word_char(self.buffer.char(pos - 1))
                {
                    pos -= 1;
                }
            }
        }
        self.cursor_col = pos - line_start;
    }

    pub fn move_word_right(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(select);

        let line_len = self.line_len(self.cursor_row);
        if self.cursor_col >= line_len {
            if self.cursor_row + 1 < self.buffer.len_lines() {
                self.cursor_row += 1;
                self.cursor_col = 0;
            }
            return;
        }

        let line_start = self.buffer.line_to_char(self.cursor_row);
        let line_end = line_start + line_len;
        let mut pos = line_start + self.cursor_col;

        if is_word_char(self.buffer.char(pos)) {
            while pos < line_end && is_word_char(self.buffer.char(pos)) {
                pos += 1;
            }
        } else if !self.buffer.char(pos).is_whitespace() {
            while pos < line_end
                && !self.buffer.char(pos).is_whitespace()
                && !is_word_char(self.buffer.char(pos))
            {
                pos += 1;
            }
        }
        while pos < line_end && self.buffer.char(pos).is_whitespace() {
            pos += 1;
        }
        self.cursor_col = pos - line_start;
    }

    pub fn move_home(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(select);
        let line = self.buffer.line(self.cursor_row).to_string();
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        let first_non_ws = trimmed
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .count();
        if self.cursor_col == first_non_ws || first_non_ws == trimmed.chars().count() {
            self.cursor_col = 0;
        } else {
            self.cursor_col = first_non_ws;
        }
    }

    pub fn move_end(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(select);
        self.cursor_col = self.line_len(self.cursor_row);
    }

    pub fn move_doc_start(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(select);
        self.cursor_row = 0;
        self.cursor_col = 0;
    }

    pub fn move_doc_end(&mut self, select: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(select);
        let last_row = self.buffer.len_lines().saturating_sub(1);
        self.cursor_row = last_row;
        self.cursor_col = self.line_len(last_row);
    }

    pub fn select_word_at_cursor(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        if self.cursor_row >= self.buffer.len_lines() {
            return;
        }
        let line = self.buffer.line(self.cursor_row).to_string();
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        let chars: Vec<char> = trimmed.chars().collect();
        if chars.is_empty() {
            return;
        }
        let idx = self.cursor_col.min(chars.len() - 1);
        let target_is_word = is_word_char(chars[idx]);
        let target_is_ws = chars[idx].is_whitespace();
        let same_class = |c: char| {
            if target_is_word {
                is_word_char(c)
            } else if target_is_ws {
                c.is_whitespace()
            } else {
                !is_word_char(c) && !c.is_whitespace()
            }
        };
        let mut start = idx;
        while start > 0 && same_class(chars[start - 1]) {
            start -= 1;
        }
        let mut end = idx + 1;
        while end < chars.len() && same_class(chars[end]) {
            end += 1;
        }
        self.selection_anchor = Some((self.cursor_row, start));
        self.cursor_col = end;
    }

    pub fn select_line_at_cursor(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        if self.cursor_row >= self.buffer.len_lines() {
            return;
        }
        self.selection_anchor = Some((self.cursor_row, 0));
        if self.cursor_row + 1 < self.buffer.len_lines() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        } else {
            self.cursor_col = self.line_len(self.cursor_row);
        }
    }

    pub fn jump_to(&mut self, row: usize, col: usize) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.selection_anchor = None;
        self.cursor_row = row.min(self.buffer.len_lines().saturating_sub(1));
        self.cursor_col = col.min(self.line_len(self.cursor_row));
    }

    pub fn scroll_lines(&mut self, delta: isize) {
        self.follow_cursor = false;
        let max_scroll = self.buffer.len_lines().saturating_sub(1);
        if delta < 0 {
            self.scroll_y = self.scroll_y.saturating_sub(delta.unsigned_abs());
        } else {
            self.scroll_y = (self.scroll_y + delta as usize).min(max_scroll);
        }
    }

    pub fn scroll_cols(&mut self, delta: isize) {
        self.follow_cursor = false;
        if delta < 0 {
            self.scroll_x = self.scroll_x.saturating_sub(delta.unsigned_abs());
        } else {
            self.scroll_x = self.scroll_x.saturating_add(delta as usize);
        }
    }

    pub fn set_cursor_from_click(&mut self, row: usize, col: usize, extend_selection: bool) {
        self.follow_cursor = true;
        self.desired_col = None;
        self.update_selection(extend_selection);
        let max_row = self.buffer.len_lines().saturating_sub(1);
        self.cursor_row = row.min(max_row);
        self.cursor_col = col.min(self.line_len(self.cursor_row));
    }

    pub fn goto_line(&mut self, one_based_line: usize) {
        self.follow_cursor = true;
        self.desired_col = None;
        let target = one_based_line.saturating_sub(1);
        self.jump_to(target, 0);
    }
}
