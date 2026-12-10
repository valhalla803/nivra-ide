use crate::layout::{char_display_width, str_display_width};

#[derive(Clone, Debug, Default)]
pub struct TextInput {
    pub text: String,
    /// Cursor position as a character index (0..=chars().count()).
    pub cursor: usize,
    /// Horizontal display-column scroll offset (used in single-line mode and per-line in multiline).
    pub scroll_x: usize,
    /// Vertical line scroll offset (used in multiline mode).
    pub scroll_y: usize,
    /// Whether newlines are permitted.
    pub multiline: bool,
}

impl TextInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn multiline() -> Self {
        Self {
            multiline: true,
            ..Self::default()
        }
    }

    pub fn with_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.chars().count();
        Self {
            text,
            cursor,
            scroll_x: 0,
            scroll_y: 0,
            multiline: false,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.text.chars().count();
        self.scroll_x = 0;
        self.scroll_y = 0;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
        self.scroll_x = 0;
        self.scroll_y = 0;
    }

    fn byte_index(&self, char_idx: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_idx)
            .map(|(b, _)| b)
            .unwrap_or(self.text.len())
    }

    pub fn insert_char(&mut self, c: char) {
        if c == '\r' || c == '\n' {
            if self.multiline {
                self.insert_newline();
            }
            return;
        }
        let byte_idx = self.byte_index(self.cursor);
        self.text.insert(byte_idx, c);
        self.cursor += 1;
    }

    pub fn insert_newline(&mut self) {
        if !self.multiline {
            return;
        }
        let byte_idx = self.byte_index(self.cursor);
        self.text.insert(byte_idx, '\n');
        self.cursor += 1;
    }

    pub fn insert_str(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        let normalized = if self.multiline {
            s.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            s.replace("\r\n", " ")
                .replace(['\r', '\n'], " ")
        };
        if normalized.is_empty() {
            return;
        }
        let byte_idx = self.byte_index(self.cursor);
        self.text.insert_str(byte_idx, &normalized);
        self.cursor += normalized.chars().count();
    }

    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let start = self.byte_index(self.cursor - 1);
        let end = self.byte_index(self.cursor);
        self.text.replace_range(start..end, "");
        self.cursor -= 1;
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        let len = self.char_len();
        if self.cursor >= len {
            return false;
        }
        let start = self.byte_index(self.cursor);
        let end = self.byte_index(self.cursor + 1);
        self.text.replace_range(start..end, "");
        true
    }

    pub fn delete_word_backward(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let chars: Vec<char> = self.text.chars().collect();
        let mut target = self.cursor;
        while target > 0 && chars[target - 1].is_whitespace() && chars[target - 1] != '\n' {
            target -= 1;
        }
        if target > 0 && chars[target - 1] == '\n' {
            if target == self.cursor {
                target -= 1;
            }
        } else {
            while target > 0 && !chars[target - 1].is_whitespace() {
                target -= 1;
            }
        }
        let start = self.byte_index(target);
        let end = self.byte_index(self.cursor);
        self.text.replace_range(start..end, "");
        self.cursor = target;
        true
    }

    pub fn delete_word_forward(&mut self) -> bool {
        let chars: Vec<char> = self.text.chars().collect();
        let len = chars.len();
        if self.cursor >= len {
            return false;
        }
        let mut target = self.cursor;
        if chars[target] == '\n' {
            target += 1;
        } else {
            while target < len && !chars[target].is_whitespace() {
                target += 1;
            }
            while target < len && chars[target].is_whitespace() && chars[target] != '\n' {
                target += 1;
            }
        }
        let start = self.byte_index(self.cursor);
        let end = self.byte_index(target);
        self.text.replace_range(start..end, "");
        true
    }

    pub fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
    }

    pub fn move_right(&mut self) {
        let len = self.char_len();
        if self.cursor < len {
            self.cursor += 1;
        }
    }

    pub fn move_word_left(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = self.cursor;
        while i > 0 && chars[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !chars[i - 1].is_whitespace() {
            i -= 1;
        }
        self.cursor = i;
    }

    pub fn move_word_right(&mut self) {
        let chars: Vec<char> = self.text.chars().collect();
        let len = chars.len();
        let mut i = self.cursor;
        while i < len && !chars[i].is_whitespace() {
            i += 1;
        }
        while i < len && chars[i].is_whitespace() {
            i += 1;
        }
        self.cursor = i;
    }

    pub fn move_home(&mut self) {
        if !self.multiline {
            self.cursor = 0;
            return;
        }
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = self.cursor;
        while i > 0 && chars[i - 1] != '\n' {
            i -= 1;
        }
        self.cursor = i;
    }

    pub fn move_end(&mut self) {
        let chars: Vec<char> = self.text.chars().collect();
        if !self.multiline {
            self.cursor = chars.len();
            return;
        }
        let mut i = self.cursor;
        while i < chars.len() && chars[i] != '\n' {
            i += 1;
        }
        self.cursor = i;
    }

    pub fn move_up(&mut self) -> bool {
        if !self.multiline {
            return false;
        }
        let (row, col) = self.cursor_row_col();
        if row == 0 {
            return false;
        }
        self.set_cursor_row_col(row - 1, col);
        true
    }

    pub fn move_down(&mut self) -> bool {
        if !self.multiline {
            return false;
        }
        let (row, col) = self.cursor_row_col();
        let line_count = self.line_count();
        if row + 1 >= line_count {
            return false;
        }
        self.set_cursor_row_col(row + 1, col);
        true
    }

    pub fn line_count(&self) -> usize {
        self.text.chars().filter(|&c| c == '\n').count() + 1
    }

    pub fn cursor_row_col(&self) -> (usize, usize) {
        let mut row = 0usize;
        let mut col = 0usize;
        for (idx, c) in self.text.chars().enumerate() {
            if idx == self.cursor {
                break;
            }
            if c == '\n' {
                row += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        (row, col)
    }

    fn set_cursor_row_col(&mut self, target_row: usize, target_col: usize) {
        let mut row = 0usize;
        let mut col = 0usize;
        for (idx, c) in self.text.chars().enumerate() {
            if row == target_row && col == target_col {
                self.cursor = idx;
                return;
            }
            if c == '\n' {
                if row == target_row {
                    self.cursor = idx;
                    return;
                }
                row += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        self.cursor = self.char_len();
    }

    /// Returns `(visible_text, cursor_display_offset)` for a single-line input box of `width` cells.
    /// Automatically updates `self.scroll_x` so the cursor is always visible within `0..width`.
    pub fn visible_slice(&mut self, width: usize) -> (String, u16) {
        if width == 0 {
            return (String::new(), 0);
        }
        let len = self.char_len();
        if self.cursor > len {
            self.cursor = len;
        }
        let cursor_vis: usize = self
            .text
            .chars()
            .take(self.cursor)
            .map(char_display_width)
            .sum();

        // Keep cursor visible inside [scroll_x, scroll_x + width - 1]
        if cursor_vis < self.scroll_x {
            self.scroll_x = cursor_vis;
        } else if cursor_vis >= self.scroll_x + width {
            self.scroll_x = cursor_vis + 1 - width;
        }

        let visible = slice_display_window(&self.text, self.scroll_x, width);
        let cursor_x = cursor_vis.saturating_sub(self.scroll_x).min(width.saturating_sub(1)) as u16;
        (visible, cursor_x)
    }

    /// Returns `(visible_lines, cursor_x_offset, cursor_y_offset)` for a multiline input box
    /// of `width` columns by `max_rows` rows. Updates `scroll_x` and `scroll_y`.
    pub fn visible_lines(&mut self, width: usize, max_rows: usize) -> (Vec<String>, u16, u16) {
        if width == 0 || max_rows == 0 {
            return (Vec::new(), 0, 0);
        }
        let len = self.char_len();
        if self.cursor > len {
            self.cursor = len;
        }

        let lines: Vec<&str> = self.text.split('\n').collect();
        let (cur_row, cur_col) = self.cursor_row_col();
        let cur_line = lines.get(cur_row).copied().unwrap_or("");
        let cursor_vis: usize = cur_line
            .chars()
            .take(cur_col)
            .map(char_display_width)
            .sum();

        if cur_row < self.scroll_y {
            self.scroll_y = cur_row;
        } else if cur_row >= self.scroll_y + max_rows {
            self.scroll_y = cur_row + 1 - max_rows;
        }
        if self.scroll_y >= lines.len() {
            self.scroll_y = lines.len().saturating_sub(1);
        }

        if cursor_vis < self.scroll_x {
            self.scroll_x = cursor_vis;
        } else if cursor_vis >= self.scroll_x + width {
            self.scroll_x = cursor_vis + 1 - width;
        }

        let mut out = Vec::with_capacity(max_rows);
        for row_idx in self.scroll_y..(self.scroll_y + max_rows).min(lines.len()) {
            let line = lines[row_idx];
            // Only apply horizontal scroll to lines that actually extend past scroll_x,
            // or apply uniformly to keep cursor alignment on the active line.
            let line_scroll = if row_idx == cur_row {
                self.scroll_x
            } else {
                let lw = str_display_width(line);
                if lw > self.scroll_x {
                    self.scroll_x
                } else {
                    0
                }
            };
            out.push(slice_display_window(line, line_scroll, width));
        }

        let cursor_x = cursor_vis
            .saturating_sub(self.scroll_x)
            .min(width.saturating_sub(1)) as u16;
        let cursor_y = cur_row
            .saturating_sub(self.scroll_y)
            .min(max_rows.saturating_sub(1)) as u16;
        (out, cursor_x, cursor_y)
    }
}

/// Extracts a substring of `s` fitting in display columns `[scroll_x, scroll_x + width)`.
pub fn slice_display_window(s: &str, scroll_x: usize, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut vis = 0usize;
    let end = scroll_x + width;
    for c in s.chars() {
        let w = char_display_width(c);
        let next_vis = vis + w;
        if next_vis <= scroll_x {
            vis = next_vis;
            continue;
        }
        if vis >= end {
            break;
        }
        if vis < scroll_x {
            // Wide character straddling the left boundary: pad the remaining cell with space
            let pad = next_vis - scroll_x;
            for _ in 0..pad.min(width) {
                out.push(' ');
            }
            vis = next_vis;
            continue;
        }
        if next_vis > end {
            // Wide character would overflow right boundary
            break;
        }
        if c == '\t' {
            for _ in 0..w {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
        vis = next_vis;
    }
    out
}
