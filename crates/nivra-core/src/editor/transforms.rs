use super::Editor;
use crate::smart_edit;

impl Editor {
    fn selected_line_bounds(&self) -> (usize, usize) {
        match self.selection_range() {
            Some(((sr, _), (er, ec))) => {
                // If selection ends at column 0 of a later line, exclude that trailing line.
                let end_row = if er > sr && ec == 0 { er - 1 } else { er };
                (sr, end_row)
            }
            None => (self.cursor_row, self.cursor_row),
        }
    }

    pub fn toggle_comment(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let ext = self
            .file_path
            .as_ref()
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .unwrap_or("");
        let prefix = smart_edit::comment_prefix(ext);
        let prefix_len = prefix.chars().count();

        let (start_row, end_row) = self.selected_line_bounds();
        let mut all_commented = true;
        let mut min_indent = usize::MAX;
        let mut has_non_empty = false;

        for row in start_row..=end_row {
            let line = self.buffer.line(row).to_string();
            let trimmed_nl = line.trim_end_matches(&['\r', '\n'][..]);
            if trimmed_nl.trim().is_empty() {
                continue;
            }
            has_non_empty = true;
            let indent = trimmed_nl.chars().take_while(|c| *c == ' ' || *c == '\t').count();
            min_indent = min_indent.min(indent);
            let after_ws: String = trimmed_nl.chars().skip(indent).collect();
            if !after_ws.starts_with(prefix) {
                all_commented = false;
            }
        }

        if !has_non_empty {
            min_indent = 0;
            all_commented = false;
        }

        let old_anchor = self.selection_anchor;
        let mut new_anchor = old_anchor;
        self.history.begin_group();

        for row in (start_row..=end_row).rev() {
            let line = self.buffer.line(row).to_string();
            let trimmed_nl = line.trim_end_matches(&['\r', '\n'][..]);
            if has_non_empty && trimmed_nl.trim().is_empty() {
                continue;
            }

            let line_start = self.buffer.line_to_char(row);
            if all_commented {
                let indent = trimmed_nl.chars().take_while(|c| *c == ' ' || *c == '\t').count();
                let after_ws: String = trimmed_nl.chars().skip(indent).collect();
                let remove_len = if after_ws.starts_with(&format!("{} ", prefix)) {
                    prefix_len + 1
                } else {
                    prefix_len
                };
                let del_start = line_start + indent;
                let cur_col = if row == self.cursor_row && self.cursor_col > indent {
                    self.cursor_col.saturating_sub(remove_len).max(indent)
                } else {
                    self.cursor_col
                };
                if let Some((ar, ac)) = new_anchor {
                    if row == ar && ac > indent {
                        new_anchor = Some((ar, ac.saturating_sub(remove_len).max(indent)));
                    }
                }
                self.remove_range(del_start, del_start + remove_len, (self.cursor_row, cur_col));
            } else {
                let insert_col = min_indent.min(trimmed_nl.chars().count());
                let old_pos = (self.cursor_row, self.cursor_col);
                let text = format!("{} ", prefix);
                let added = prefix_len + 1;
                let new_col = if row == old_pos.0 && old_pos.1 >= insert_col {
                    old_pos.1 + added
                } else {
                    old_pos.1
                };
                if let Some((ar, ac)) = new_anchor {
                    if row == ar && ac >= insert_col {
                        new_anchor = Some((ar, ac + added));
                    }
                }
                self.insert_raw_at(line_start + insert_col, &text, old_pos, (old_pos.0, new_col));
            }
        }

        self.history.end_group();
        self.selection_anchor = new_anchor;
    }

    fn line_text_clean(&self, row: usize) -> String {
        self.buffer
            .line(row)
            .to_string()
            .trim_end_matches(&['\r', '\n'][..])
            .to_string()
    }

    fn replace_line_range(
        &mut self,
        start_row: usize,
        end_row: usize,
        new_lines: &[String],
        target_cursor: (usize, usize),
    ) {
        let start_char = self.buffer.line_to_char(start_row);
        let end_char = if end_row + 1 < self.buffer.len_lines() {
            self.buffer.line_to_char(end_row + 1)
        } else {
            self.buffer.len_chars()
        };

        let nl = self.line_ending;
        let mut replacement = new_lines.join(nl);
        if end_row + 1 < self.buffer.len_lines() {
            replacement.push_str(nl);
        }

        let saved_before = (self.cursor_row, self.cursor_col);
        self.history.begin_group();
        self.remove_range(start_char, end_char, (start_row, 0));
        self.insert_raw_at(start_char, &replacement, saved_before, target_cursor);
        self.history.end_group();
    }

    pub fn move_lines_up(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let (start_row, end_row) = self.selected_line_bounds();
        if start_row == 0 {
            return;
        }

        let mut lines = Vec::new();
        for row in start_row..=end_row {
            lines.push(self.line_text_clean(row));
        }
        lines.push(self.line_text_clean(start_row - 1));

        let new_cursor = (self.cursor_row.saturating_sub(1), self.cursor_col);
        self.selection_anchor = self
            .selection_anchor
            .map(|(r, c)| (r.saturating_sub(1), c));
        self.replace_line_range(start_row - 1, end_row, &lines, new_cursor);
    }

    pub fn move_lines_down(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let (start_row, end_row) = self.selected_line_bounds();
        let max_row = self.buffer.len_lines().saturating_sub(1);
        if end_row + 1 >= self.buffer.len_lines() {
            return;
        }

        let mut lines = vec![self.line_text_clean(end_row + 1)];
        for row in start_row..=end_row {
            lines.push(self.line_text_clean(row));
        }

        let linewise_at_bottom = self
            .selection_range()
            .is_some_and(|((sr, _), (er, ec))| er > sr && ec == 0 && er == max_row);

        let new_cursor = if linewise_at_bottom && self.cursor_row == max_row {
            (max_row, self.line_len(end_row))
        } else {
            ((self.cursor_row + 1).min(max_row), self.cursor_col)
        };
        self.selection_anchor = self.selection_anchor.map(|(r, c)| {
            if linewise_at_bottom && r == max_row {
                (max_row, self.line_len(end_row))
            } else {
                ((r + 1).min(max_row), c)
            }
        });
        self.replace_line_range(start_row, end_row + 1, &lines, new_cursor);
    }

    pub fn duplicate_lines_down(&mut self) {
        self.follow_cursor = true;
        self.desired_col = None;
        let (start_row, end_row) = self.selected_line_bounds();
        let count = end_row - start_row + 1;

        let mut block = Vec::with_capacity(count);
        for row in start_row..=end_row {
            block.push(self.line_text_clean(row));
        }

        let mut combined = block.clone();
        combined.extend(block);

        let cursor_in_bounds = self.cursor_row.clamp(start_row, end_row);
        let new_cursor = (cursor_in_bounds + count, self.cursor_col);
        self.selection_anchor = None;
        self.replace_line_range(start_row, end_row, &combined, new_cursor);
    }

    pub fn word_under_cursor(&self) -> Option<String> {
        if self.cursor_row >= self.buffer.len_lines() {
            return None;
        }
        let line = self.line_text_clean(self.cursor_row);
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return None;
        }

        let is_ident = |c: char| c.is_alphanumeric() || c == '_';
        let mut idx = self.cursor_col.min(chars.len().saturating_sub(1));

        // If cursor is right after a word (e.g. `s|`), look one char to the left.
        if !is_ident(chars[idx]) {
            let prev_idx = self.cursor_col.saturating_sub(1);
            if self.cursor_col > 0 && prev_idx < chars.len() && is_ident(chars[prev_idx]) {
                idx = prev_idx;
            } else {
                return None;
            }
        }

        let mut start = idx;
        while start > 0 && is_ident(chars[start - 1]) {
            start -= 1;
        }
        let mut end = idx + 1;
        while end < chars.len() && is_ident(chars[end]) {
            end += 1;
        }

        Some(chars[start..end].iter().collect())
    }

    pub fn rename_word(&mut self, old_word: &str, new_word: &str) -> usize {
        self.follow_cursor = true;
        self.desired_col = None;
        if old_word.is_empty() || old_word == new_word {
            return 0;
        }

        let old_chars: Vec<char> = old_word.chars().collect();
        let w_len = old_chars.len();
        let is_ident = |c: char| c.is_alphanumeric() || c == '_';

        let mut ranges = Vec::new();
        for (row, line) in self.buffer.lines().enumerate() {
            let line_str = line.to_string();
            let trimmed = line_str.trim_end_matches(&['\r', '\n'][..]);
            let chars: Vec<char> = trimmed.chars().collect();
            if chars.len() < w_len {
                continue;
            }

            let line_start = self.buffer.line_to_char(row);
            let mut col = 0;
            while col + w_len <= chars.len() {
                let left_ok = col == 0 || !is_ident(chars[col - 1]);
                let right_ok = col + w_len == chars.len() || !is_ident(chars[col + w_len]);

                if left_ok && right_ok && chars[col..col + w_len] == old_chars[..] {
                    ranges.push((line_start + col, line_start + col + w_len));
                    col += w_len;
                } else {
                    col += 1;
                }
            }
        }

        let count = ranges.len();
        if count == 0 {
            return 0;
        }

        let saved_cursor = (self.cursor_row, self.cursor_col);
        self.selection_anchor = None;
        self.history.begin_group();

        for (start, end) in ranges.into_iter().rev() {
            let pos = self.char_idx_to_pos(start);
            self.remove_range(start, end, pos);
            self.jump_to(pos.0, pos.1);
            if !new_word.is_empty() {
                self.insert_str(new_word);
            }
        }

        self.history.end_group();
        self.jump_to(saved_cursor.0, saved_cursor.1);
        count
    }
}
