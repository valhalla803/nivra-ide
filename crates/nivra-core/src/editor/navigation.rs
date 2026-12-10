use super::Editor;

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
        self.update_selection(select);
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.cursor_col = self.cursor_col.min(self.line_len(self.cursor_row));
        }
    }

    pub fn move_down(&mut self, select: bool) {
        self.update_selection(select);
        if self.cursor_row + 1 < self.buffer.len_lines() {
            self.cursor_row += 1;
            self.cursor_col = self.cursor_col.min(self.line_len(self.cursor_row));
        }
    }

    pub fn page_up(&mut self, amount: usize, select: bool) {
        self.update_selection(select);
        self.cursor_row = self.cursor_row.saturating_sub(amount);
        self.cursor_col = self.cursor_col.min(self.line_len(self.cursor_row));
    }

    pub fn page_down(&mut self, amount: usize, select: bool) {
        self.update_selection(select);
        let max_row = self.buffer.len_lines().saturating_sub(1);
        self.cursor_row = (self.cursor_row + amount).min(max_row);
        self.cursor_col = self.cursor_col.min(self.line_len(self.cursor_row));
    }

    pub fn move_left(&mut self, select: bool) {
        self.update_selection(select);
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.cursor_col = self.line_len(self.cursor_row);
        }
    }

    pub fn move_right(&mut self, select: bool) {
        self.update_selection(select);
        if self.cursor_col < self.line_len(self.cursor_row) {
            self.cursor_col += 1;
        } else if self.cursor_row + 1 < self.buffer.len_lines() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        }
    }

    pub fn move_home(&mut self, select: bool) {
        self.update_selection(select);
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self, select: bool) {
        self.update_selection(select);
        self.cursor_col = self.line_len(self.cursor_row);
    }

    pub fn jump_to(&mut self, row: usize, col: usize) {
        self.follow_cursor = true;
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

    pub fn set_cursor_from_click(&mut self, row: usize, col: usize, extend_selection: bool) {
        self.follow_cursor = true;
        self.update_selection(extend_selection);
        let max_row = self.buffer.len_lines().saturating_sub(1);
        self.cursor_row = row.min(max_row);
        self.cursor_col = col.min(self.line_len(self.cursor_row));
    }

    pub fn goto_line(&mut self, one_based_line: usize) {
        self.follow_cursor = true;
        let target = one_based_line.saturating_sub(1);
        self.jump_to(target, 0);
    }
}
