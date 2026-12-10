use super::TextInput;
use crate::layout::{char_display_width, str_display_width};

impl TextInput {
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
