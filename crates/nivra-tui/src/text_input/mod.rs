mod viewport;

pub use viewport::slice_display_window;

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
}
