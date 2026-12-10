use super::App;
use nivra_lsp::protocol::{normalize_abs_path, utf16_col_to_char};
use nivra_lsp::{find_spec_for_path, Diagnostic, DiagnosticSeverity};
use std::path::PathBuf;

impl App {
    pub fn active_diagnostics(&self) -> &[Diagnostic] {
        let Some(ref path) = self.workspace.active().file_path else {
            return &[];
        };
        let key = normalize_abs_path(path);
        self.diagnostics.get(&key).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn active_diagnostic_counts(&self) -> (usize, usize) {
        let mut errors = 0;
        let mut warnings = 0;
        for d in self.active_diagnostics() {
            match d.severity {
                DiagnosticSeverity::Error => errors += 1,
                DiagnosticSeverity::Warning => warnings += 1,
                _ => {}
            }
        }
        (errors, warnings)
    }

    pub fn diagnostic_at_cursor(&self) -> Option<&Diagnostic> {
        self.diagnostic_at_cursor_with_index().map(|(d, _, _)| d)
    }

    pub fn diagnostic_at_cursor_with_index(&self) -> Option<(&Diagnostic, usize, usize)> {
        let editor = self.workspace.active();
        let row = editor.cursor_row;
        let col = editor.cursor_col;
        let diags = self.active_diagnostics();

        let on_line: Vec<&Diagnostic> = diags
            .iter()
            .filter(|d| row >= d.start_line && row <= d.end_line)
            .collect();
        if on_line.is_empty() {
            return None;
        }
        let total = on_line.len();
        if let Some((idx, d)) = on_line.iter().enumerate().find(|(_, d)| {
            if d.start_line == d.end_line {
                col >= d.start_col && col <= d.end_col
            } else if row == d.start_line {
                col >= d.start_col
            } else if row == d.end_line {
                col <= d.end_col
            } else {
                true
            }
        }) {
            return Some((*d, idx + 1, total));
        }
        Some((on_line[0], 1, total))
    }

    pub(super) fn next_diagnostic(&mut self) {
        let (row, col) = {
            let e = self.workspace.active();
            (e.cursor_row, e.cursor_col)
        };
        let diags = self.active_diagnostics().to_vec();
        if diags.is_empty() {
            self.status_message = Some("No diagnostics in current file".to_string());
            return;
        }
        let next = diags
            .iter()
            .find(|d| (d.start_line, d.start_col) > (row, col))
            .or_else(|| diags.first());
        if let Some(d) = next {
            self.workspace.active_mut().jump_to(d.start_line, d.start_col);
        }
    }

    pub(super) fn prev_diagnostic(&mut self) {
        let (row, col) = {
            let e = self.workspace.active();
            (e.cursor_row, e.cursor_col)
        };
        let diags = self.active_diagnostics().to_vec();
        if diags.is_empty() {
            self.status_message = Some("No diagnostics in current file".to_string());
            return;
        }
        let prev = diags
            .iter()
            .rev()
            .find(|d| (d.start_line, d.start_col) < (row, col))
            .or_else(|| diags.last());
        if let Some(d) = prev {
            self.workspace.active_mut().jump_to(d.start_line, d.start_col);
        }
    }

    pub(super) fn request_diagnostics_for(&self, server_id: &str) {
        for buf in &self.workspace.buffers {
            if let Some(ref path) = buf.file_path {
                if find_spec_for_path(path).is_some_and(|s| s.id == server_id) {
                    self.lsp.request_diagnostics(path);
                }
            }
        }
    }

    pub(super) fn convert_diagnostics_utf16_to_char(
        &self,
        path: &PathBuf,
        mut items: Vec<Diagnostic>,
    ) -> Vec<Diagnostic> {
        let target = normalize_abs_path(path);
        let Some(buf) = self.workspace.buffers.iter().find(|b| {
            b.file_path
                .as_ref()
                .is_some_and(|p| normalize_abs_path(p) == target)
        }) else {
            return items;
        };

        for d in &mut items {
            if d.start_line < buf.buffer.len_lines() {
                let line = buf.buffer.line(d.start_line).to_string();
                let clean = line.trim_end_matches(&['\r', '\n'][..]);
                d.start_col = utf16_col_to_char(clean, d.start_col);
            }
            if d.end_line < buf.buffer.len_lines() {
                let line = buf.buffer.line(d.end_line).to_string();
                let clean = line.trim_end_matches(&['\r', '\n'][..]);
                d.end_col = utf16_col_to_char(clean, d.end_col);
            }
        }
        items
    }

    pub(super) fn rebuild_diagnostics(&mut self, path: PathBuf) {
        let mut merged = Vec::new();
        if let Some(items) = self.pushed_diagnostics.get(&path) {
            merged.extend(items.iter().cloned());
        }
        if let Some(items) = self.pulled_diagnostics.get(&path) {
            for item in items {
                let duplicate = merged.iter().any(|d| {
                    d.start_line == item.start_line
                        && d.start_col == item.start_col
                        && d.message == item.message
                });
                if !duplicate {
                    merged.push(item.clone());
                }
            }
        }
        merged.sort_by_key(|d| (d.start_line, d.severity, d.start_col));
        self.diagnostics.insert(path, merged);
    }
}
