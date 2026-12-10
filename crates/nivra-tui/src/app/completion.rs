use super::{App, Focus};
use nivra_lsp::protocol::{normalize_abs_path, utf16_col_to_char};
use nivra_lsp::{CompletionItem, LspEvent};
use std::time::Duration;

pub struct CompletionPopup {
    pub items: Vec<CompletionItem>,
    pub filtered: Vec<usize>,
    pub selected: usize,
    pub scroll_y: usize,
    pub start_row: usize,
    pub start_col: usize,
    pub initial_col: usize,
    pub allow_empty_prefix: bool,
}

impl CompletionPopup {
    pub fn new(
        items: Vec<CompletionItem>,
        start_row: usize,
        start_col: usize,
        initial_col: usize,
        prefix: &str,
        allow_empty_prefix: bool,
    ) -> Self {
        let mut popup = Self {
            items,
            filtered: Vec::new(),
            selected: 0,
            scroll_y: 0,
            start_row,
            start_col,
            initial_col,
            allow_empty_prefix,
        };
        popup.refilter(prefix);
        popup
    }

    pub fn refilter(&mut self, prefix: &str) {
        let needle = prefix.to_lowercase();
        self.filtered = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                needle.is_empty() || item.filter_text.to_lowercase().contains(&needle)
            })
            .map(|(i, _)| i)
            .collect();

        if !needle.is_empty() {
            self.filtered.sort_by_key(|&i| {
                let starts = self.items[i]
                    .filter_text
                    .to_lowercase()
                    .starts_with(&needle);
                (!starts, self.items[i].label.len())
            });
        }

        self.selected = 0;
        self.scroll_y = 0;
    }

    pub fn move_up(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        if self.selected == 0 {
            self.selected = self.filtered.len() - 1;
        } else {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.filtered.len();
    }

    pub fn adjust_scroll(&mut self, view_height: usize) {
        if view_height == 0 {
            return;
        }
        if self.selected < self.scroll_y {
            self.scroll_y = self.selected;
        } else if self.selected >= self.scroll_y + view_height {
            self.scroll_y = self.selected + 1 - view_height;
        }
    }

    pub fn selected_item(&self) -> Option<&CompletionItem> {
        let &idx = self.filtered.get(self.selected)?;
        self.items.get(idx)
    }
}

impl App {
    pub(super) fn handle_completion_event(&mut self, event: LspEvent) {
        if let LspEvent::Completions { path, seq, items } = event {
            if seq == self.completion_seq && !items.is_empty() {
                let active_matches = self
                    .workspace
                    .active()
                    .file_path
                    .as_ref()
                    .map(|p| normalize_abs_path(p))
                    .is_some_and(|p| p == path);
                if active_matches && self.focus == Focus::Editor {
                    let (start_row, start_col, prefix) = self.completion_prefix();
                    let cur_col = self.workspace.active().cursor_col;
                    let allow_empty = prefix.is_empty();
                    let popup = CompletionPopup::new(
                        items,
                        start_row,
                        start_col,
                        cur_col,
                        &prefix,
                        allow_empty,
                    );
                    if !popup.filtered.is_empty() {
                        self.completion = Some(popup);
                    }
                }
            }
        }
    }

    pub(super) fn poll_completion_debounce(&mut self) {
        if let Some(since) = self.completion_pending_since {
            if since.elapsed() >= Duration::from_millis(100) {
                self.completion_pending_since = None;
                if self.focus == Focus::Editor && self.completion.is_none() {
                    self.trigger_completion(false);
                }
            }
        }
    }

    fn completion_prefix(&self) -> (usize, usize, String) {
        let editor = self.workspace.active();
        let row = editor.cursor_row;
        let col = editor.cursor_col;
        let line = editor.buffer.line(row).to_string();
        let chars: Vec<char> = line.trim_end_matches(&['\r', '\n'][..]).chars().collect();
        let end = col.min(chars.len());
        let mut start = end;
        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
            start -= 1;
        }
        let prefix: String = chars[start..end].iter().collect();
        (row, start, prefix)
    }

    pub(super) fn trigger_completion(&mut self, manual: bool) {
        self.flush_lsp_changes();
        let utf16_col = self.active_utf16_col();
        let editor = self.workspace.active();
        let Some(ref path) = editor.file_path else {
            return;
        };
        let row = editor.cursor_row;
        self.completion_seq = self.completion_seq.wrapping_add(1);
        self.lsp
            .request_completion(path, row, utf16_col, self.completion_seq);
        if manual {
            if let Some(p) = self.completion.as_mut() {
                p.allow_empty_prefix = true;
            }
        }
    }

    pub(super) fn accept_completion(&mut self) {
        let Some(popup) = self.completion.take() else {
            return;
        };
        let Some(item) = popup.selected_item().cloned() else {
            return;
        };

        // If the server provided a textEdit range on the current line, adjust end_col for edits
        // made since the popup opened (typing or backspacing).
        if let Some((sl, sc_u16, el, ec_u16)) = item.replace_range {
            let editor = self.workspace.active();
            if sl == el && sl == editor.cursor_row && sl < editor.buffer.len_lines() {
                let line = editor.buffer.line(sl).to_string();
                let clean = line.trim_end_matches(&['\r', '\n'][..]);
                let line_len = clean.chars().count();
                let start_col = utf16_col_to_char(clean, sc_u16).min(line_len);
                let orig_end = utf16_col_to_char(clean, ec_u16).min(line_len);
                let delta = editor.cursor_col as isize - popup.initial_col as isize;
                let adjusted_end = (orig_end as isize + delta)
                    .max(start_col as isize)
                    .min(line_len as isize) as usize;
                let end_col = adjusted_end.max(editor.cursor_col.min(line_len));
                let line_start = editor.buffer.line_to_char(sl);
                let start_char = line_start + start_col;
                let end_char = (line_start + end_col).min(editor.buffer.len_chars());
                let insert_text = item.insert_text;
                self.edit_active(|e| {
                    e.selection_anchor = None;
                    e.replace_range(start_char, end_char, &insert_text);
                });
                return;
            }
        }

        let insert_text = item.insert_text;
        let cur_row = self.workspace.active().cursor_row;
        let cur_col = self.workspace.active().cursor_col;

        self.edit_active(|e| {
            e.selection_anchor = None;
            if e.cursor_row == popup.start_row && cur_row == popup.start_row {
                let line_start = e.buffer.line_to_char(cur_row);
                let start_char = line_start + popup.start_col.min(cur_col);
                let end_char = line_start + cur_col;
                e.replace_range(start_char, end_char, &insert_text);
            } else {
                e.insert_str(&insert_text);
            }
        });
    }

    pub(super) fn update_completion_filter(&mut self) {
        let (row, start_col, prefix) = self.completion_prefix();
        let cur_col = self.workspace.active().cursor_col;
        let after_trigger = {
            let line = self.workspace.active().buffer.line(row).to_string();
            let chars: Vec<char> = line.chars().collect();
            start_col > 0 && matches!(chars.get(start_col - 1), Some('.') | Some(':'))
        };

        if let Some(popup) = self.completion.as_mut() {
            if row != popup.start_row
                || cur_col < popup.start_col
                || start_col != popup.start_col
                || (prefix.is_empty() && !after_trigger && !popup.allow_empty_prefix)
            {
                self.completion = None;
                return;
            }
            popup.refilter(&prefix);
            if popup.filtered.is_empty() {
                self.completion = None;
            }
        }
    }

    pub(super) fn is_double_colon_before_cursor(&self) -> bool {
        let editor = self.workspace.active();
        let line = editor.buffer.line(editor.cursor_row).to_string();
        let chars: Vec<char> = line.chars().collect();
        editor.cursor_col >= 2
            && chars.get(editor.cursor_col - 1) == Some(&':')
            && chars.get(editor.cursor_col - 2) == Some(&':')
    }
}
