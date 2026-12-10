use super::{App, Focus};
use nivra_lsp::protocol::{char_col_to_utf16, normalize_abs_path, utf16_col_to_char};
use nivra_lsp::{
    find_server_binary, Diagnostic, DiagnosticSeverity, InstallEvent, LocationTarget, LspEvent,
    LspLanguage,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};

impl App {
    pub fn tick(&mut self) {
        for event in self.installer.poll_events() {
            match event {
                InstallEvent::Progress { message, .. } => {
                    self.status_message = Some(message);
                }
                InstallEvent::Finished { lang, .. } => {
                    self.lsp.clear_missing_cache(lang);
                    self.noticed_missing_lsp.remove(&lang);
                    self.status_message = Some(format!("Starting {}...", lang.server_name()));
                    if self.lsp.ensure_server(lang) {
                        self.sync_open_buffers_for(lang);
                    }
                }
                InstallEvent::Failed { lang, error } => {
                    self.status_message =
                        Some(format!("{} install failed: {}", lang.server_name(), error));
                }
            }
        }

        for event in self.lsp.poll_events() {
            match event {
                LspEvent::ServerStarted { lang } => {
                    self.status_message = Some(format!("{} active", lang.server_name()));
                    self.sync_open_buffers_for(lang);
                }
                LspEvent::ServerError { lang, message } => {
                    self.status_message = Some(format!("{}: {}", lang.server_name(), message));
                }
                LspEvent::Progress { lang, message } => {
                    self.status_message = match message {
                        Some(msg) => Some(format!("{}: {}", lang.server_name(), msg)),
                        None => Some(format!("{} ready", lang.server_name())),
                    };
                }
                LspEvent::Diagnostics { path, items } => {
                    let converted = self.convert_diagnostics_utf16_to_char(&path, items);
                    self.pushed_diagnostics.insert(path.clone(), converted);
                    self.rebuild_diagnostics(path);
                }
                LspEvent::PullDiagnostics { path, items } => {
                    let converted = self.convert_diagnostics_utf16_to_char(&path, items);
                    self.pulled_diagnostics.insert(path.clone(), converted);
                    self.rebuild_diagnostics(path);
                }
                LspEvent::DiagnosticRefresh { lang } => {
                    self.request_diagnostics_for(lang);
                }
                LspEvent::Definition { seq, target } => {
                    if seq == self.lsp_req_seq {
                        match target {
                            Some(loc) => self.jump_to_definition(loc),
                            None => {
                                self.status_message = Some("Definition not found".to_string());
                            }
                        }
                    }
                }
                LspEvent::Hover { seq, info } => {
                    if seq == self.lsp_req_seq && self.focus == Focus::Editor {
                        self.hover_scroll = 0;
                        self.hover = info.or_else(|| {
                            self.status_message = Some("No hover info".to_string());
                            None
                        });
                    }
                }
                ev @ LspEvent::Completions { .. } => self.handle_completion_event(ev),
            }
        }

        if let Some(since) = self.lsp_dirty_since {
            if since.elapsed() >= Duration::from_millis(200) {
                self.flush_lsp_changes();
            }
        }

        self.poll_completion_debounce();
    }

    pub fn sync_active_to_lsp(&mut self) {
        let editor = self.workspace.active();
        if let Some(ref path) = editor.file_path {
            self.lsp.open_document(path, &editor.buffer.to_string());
        }
    }

    fn sync_open_buffers_for(&mut self, lang: LspLanguage) {
        for buf in &self.workspace.buffers {
            if let Some(ref path) = buf.file_path {
                if LspLanguage::from_path(path) == Some(lang) {
                    self.lsp.open_document(path, &buf.buffer.to_string());
                }
            }
        }
    }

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

    pub(super) fn mark_lsp_dirty(&mut self) {
        let active_path = self.workspace.active().file_path.clone();
        if self.lsp_dirty_path.is_some() && self.lsp_dirty_path != active_path {
            self.flush_lsp_changes();
        }
        self.lsp_dirty_since = Some(Instant::now());
        self.lsp_dirty_path = active_path;
    }

    pub fn check_lsp_for_active_file(&mut self) {
        let Some(path) = self.workspace.active().file_path.as_deref() else {
            return;
        };
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if self.noticed_missing_lsp.contains(&lang) || self.installer.is_installing(lang) {
            return;
        }
        if find_server_binary(lang).is_none() {
            self.noticed_missing_lsp.insert(lang);
            self.status_message = Some(format!(
                "{} not installed (F1 -> Install {})",
                lang.server_name(),
                lang.server_name()
            ));
        }
    }

    fn request_diagnostics_for(&self, lang: LspLanguage) {
        for buf in &self.workspace.buffers {
            if let Some(ref path) = buf.file_path {
                if LspLanguage::from_path(path) == Some(lang) {
                    self.lsp.request_diagnostics(path);
                }
            }
        }
    }

    fn convert_diagnostics_utf16_to_char(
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

    fn rebuild_diagnostics(&mut self, path: PathBuf) {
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

    pub(super) fn flush_lsp_changes(&mut self) {
        if self.lsp_dirty_since.take().is_some() {
            let dirty_path = self.lsp_dirty_path.take();
            if let Some(target_path) = dirty_path {
                let target_norm = normalize_abs_path(&target_path);
                if let Some(buf) = self.workspace.buffers.iter().find(|b| {
                    b.file_path
                        .as_ref()
                        .is_some_and(|p| normalize_abs_path(p) == target_norm)
                }) {
                    self.lsp
                        .change_document(&target_path, &buf.buffer.to_string());
                    return;
                }
            }
            let editor = self.workspace.active();
            if let Some(ref path) = editor.file_path {
                self.lsp.change_document(path, &editor.buffer.to_string());
            }
        } else {
            self.lsp_dirty_path = None;
        }
    }

    pub(super) fn active_utf16_col(&self) -> usize {
        let editor = self.workspace.active();
        if editor.cursor_row < editor.buffer.len_lines() {
            let line = editor.buffer.line(editor.cursor_row).to_string();
            let clean = line.trim_end_matches(&['\r', '\n'][..]);
            char_col_to_utf16(clean, editor.cursor_col)
        } else {
            editor.cursor_col
        }
    }

    pub(super) fn trigger_definition(&mut self) {
        self.flush_lsp_changes();
        let utf16_col = self.active_utf16_col();
        let editor = self.workspace.active();
        let Some(ref path) = editor.file_path else {
            return;
        };
        let row = editor.cursor_row;
        self.lsp_req_seq = self.lsp_req_seq.wrapping_add(1);
        self.lsp
            .request_definition(path, row, utf16_col, self.lsp_req_seq);
    }

    pub(super) fn trigger_hover(&mut self) {
        self.flush_lsp_changes();
        let utf16_col = self.active_utf16_col();
        let editor = self.workspace.active();
        let Some(ref path) = editor.file_path else {
            return;
        };
        let row = editor.cursor_row;
        self.lsp_req_seq = self.lsp_req_seq.wrapping_add(1);
        self.lsp
            .request_hover(path, row, utf16_col, self.lsp_req_seq);
    }

    fn jump_to_definition(&mut self, target: LocationTarget) {
        let cur_editor = self.workspace.active();
        if let Some(ref cur_path) = cur_editor.file_path {
            self.nav_history.push(LocationTarget {
                path: cur_path.clone(),
                line: cur_editor.cursor_row,
                col: cur_editor.cursor_col,
            });
        }

        let target_canon = normalize_abs_path(&target.path);
        let same_file = self
            .workspace
            .active()
            .file_path
            .as_ref()
            .map(|p| normalize_abs_path(p))
            .is_some_and(|p| p == target_canon);

        if !same_file {
            self.open_file_in_workspace(target.path);
        }

        let active = self.workspace.active_mut();
        let char_col = if target.line < active.buffer.len_lines() {
            let line = active.buffer.line(target.line).to_string();
            let clean = line.trim_end_matches(&['\r', '\n'][..]);
            utf16_col_to_char(clean, target.col)
        } else {
            target.col
        };
        active.jump_to(target.line, char_col);
    }

    pub(super) fn jump_back_definition(&mut self) -> bool {
        let Some(prev) = self.nav_history.pop() else {
            return false;
        };
        let prev_canon = normalize_abs_path(&prev.path);
        let same_file = self
            .workspace
            .active()
            .file_path
            .as_ref()
            .map(|p| normalize_abs_path(p))
            .is_some_and(|p| p == prev_canon);

        if !same_file {
            self.open_file_in_workspace(prev.path);
        }
        self.workspace.active_mut().jump_to(prev.line, prev.col);
        true
    }
}
