use super::{App, Focus};
use nivra_lsp::protocol::{char_col_to_utf16, normalize_abs_path, utf16_col_to_char};
use nivra_lsp::{
    find_server_binary, find_spec_by_id, find_spec_for_path, InstallEvent, LocationTarget, LspEvent,
};
use std::time::{Duration, Instant};

impl App {
    pub fn tick(&mut self) {
        for event in self.installer.poll_events() {
            match event {
                InstallEvent::Progress { id, message } => {
                    self.status_message = Some(message.clone());
                    if let Some(mgr) = self.lsp_manager.as_mut() {
                        mgr.status_by_id.insert(id, message);
                    }
                }
                InstallEvent::Finished { id, .. } => {
                    self.lsp.clear_missing_cache(&id);
                    self.noticed_missing_lsp.remove(&id);
                    let server_name = find_spec_by_id(&id)
                        .map(|s| s.server)
                        .unwrap_or_else(|| id.clone());
                    let msg = format!("Installed {} — ready", server_name);
                    self.status_message = Some(msg.clone());
                    if let Some(mgr) = self.lsp_manager.as_mut() {
                        mgr.refresh_cache();
                        mgr.status_by_id.insert(id.clone(), msg);
                    }
                    if let Some(spec) = find_spec_by_id(&id) {
                        if self.lsp.ensure_server(&spec) {
                            self.sync_open_buffers_for(&id);
                        }
                    }
                }
                InstallEvent::Failed { id, error } => {
                    let server_name = find_spec_by_id(&id)
                        .map(|s| s.server)
                        .unwrap_or_else(|| id.clone());
                    let msg = format!("{}: {}", server_name, error);
                    self.status_message = Some(msg.clone());
                    if let Some(mgr) = self.lsp_manager.as_mut() {
                        mgr.status_by_id.insert(id, msg);
                    }
                }
                InstallEvent::Uninstalled { id } => {
                    self.lsp.stop_server(&id);
                    if let Some(mgr) = self.lsp_manager.as_mut() {
                        mgr.refresh_cache();
                    }
                }
            }
        }

        for event in self.lsp.poll_events() {
            match event {
                LspEvent::ServerStarted { id } => {
                    let name = find_spec_by_id(&id)
                        .map(|s| s.server)
                        .unwrap_or_else(|| id.clone());
                    self.status_message = Some(format!("{} active", name));
                    self.sync_open_buffers_for(&id);
                }
                LspEvent::ServerError { id, message } => {
                    let name = find_spec_by_id(&id)
                        .map(|s| s.server)
                        .unwrap_or_else(|| id.clone());
                    self.status_message = Some(format!("{}: {}", name, message));
                }
                LspEvent::Progress { id, message } => {
                    let name = find_spec_by_id(&id)
                        .map(|s| s.server)
                        .unwrap_or_else(|| id.clone());
                    self.status_message = match message {
                        Some(msg) => Some(format!("{}: {}", name, msg)),
                        None => Some(format!("{} ready", name)),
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
                LspEvent::DiagnosticRefresh { id } => {
                    self.request_diagnostics_for(&id);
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

    fn sync_open_buffers_for(&mut self, server_id: &str) {
        for buf in &self.workspace.buffers {
            if let Some(ref path) = buf.file_path {
                if find_spec_for_path(path).is_some_and(|s| s.id == server_id) {
                    self.lsp.open_document(path, &buf.buffer.to_string());
                }
            }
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
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if self.noticed_missing_lsp.contains(&spec.id) || self.installer.is_installing(&spec.id) {
            return;
        }
        if find_server_binary(&spec).is_none() {
            self.noticed_missing_lsp.insert(spec.id);
            self.status_message = Some(format!(
                "{} not installed (Alt+M -> LSP Manager)",
                spec.server
            ));
        }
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
