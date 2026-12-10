use super::{apply_text_input_key, App, TextInputAction};
use crate::text_input::TextInput;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nivra_lsp::{
    all_servers, binary_source_label, ensure_custom_config_file, find_server_binary,
    reload_registry, LspServerSpec,
};
use std::collections::HashMap;

pub struct LspManagerPopup {
    pub query: TextInput,
    pub servers: Vec<LspServerSpec>,
    pub filtered: Vec<usize>,
    pub selected: usize,
    pub scroll_y: usize,
    pub source_cache: HashMap<String, Option<&'static str>>,
    pub status_by_id: HashMap<String, String>,
}

impl LspManagerPopup {
    pub fn new() -> Self {
        let mut popup = Self {
            query: TextInput::new(),
            servers: Vec::new(),
            filtered: Vec::new(),
            selected: 0,
            scroll_y: 0,
            source_cache: HashMap::new(),
            status_by_id: HashMap::new(),
        };
        popup.refresh_cache();
        popup.update_filter();
        popup
    }

    pub fn refresh_cache(&mut self) {
        self.servers = all_servers();
        self.source_cache.clear();
        for spec in &self.servers {
            self.source_cache
                .insert(spec.id.clone(), binary_source_label(spec));
        }
        self.update_filter();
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

    pub fn insert_str(&mut self, s: &str) {
        self.query.insert_str(s);
        self.update_filter();
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.filtered.len() {
            self.selected += 1;
        }
    }

    pub fn selected_spec(&self) -> Option<LspServerSpec> {
        let idx = *self.filtered.get(self.selected)?;
        self.servers.get(idx).cloned()
    }

    pub fn update_filter(&mut self) {
        let q = self.query.as_str().trim().to_lowercase();
        self.filtered = self
            .servers
            .iter()
            .enumerate()
            .filter(|(_, spec)| {
                q.is_empty()
                    || spec.id.to_lowercase().contains(&q)
                    || spec.name.to_lowercase().contains(&q)
                    || spec.server.to_lowercase().contains(&q)
                    || spec.extensions_label().to_lowercase().contains(&q)
                    || spec.install_method_label().to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect();
        if self.selected >= self.filtered.len() {
            self.selected = self.filtered.len().saturating_sub(1);
        }
        self.scroll_y = self.scroll_y.min(self.selected);
    }
}

impl App {
    pub(super) fn open_lsp_manager(&mut self) {
        self.palette = None;
        self.finder = None;
        self.modal = None;
        let _ = reload_registry();
        self.lsp_manager = Some(LspManagerPopup::new());
    }

    pub(super) fn open_custom_lsp_config(&mut self) {
        self.lsp_manager = None;
        self.palette = None;
        match ensure_custom_config_file() {
            Ok(path) => {
                self.open_file_in_workspace(path);
                self.status_message =
                    Some("Edit lsp.json & press Ctrl+S to hot-reload custom LSP servers".to_string());
            }
            Err(err) => {
                self.status_message = Some(format!("Failed to open lsp.json: {}", err));
            }
        }
    }

    pub(super) fn install_lsp_server(&mut self, spec: LspServerSpec) {
        if find_server_binary(&spec).is_some() {
            let msg = format!("{} is already installed", spec.server);
            self.status_message = Some(msg.clone());
            if let Some(mgr) = self.lsp_manager.as_mut() {
                mgr.source_cache
                    .insert(spec.id.clone(), binary_source_label(&spec));
                mgr.status_by_id.insert(spec.id, msg);
            }
            return;
        }
        let id = spec.id.clone();
        let server = spec.server.clone();
        if self.installer.install(spec) {
            let msg = format!("Starting {} install...", server);
            self.status_message = Some(msg.clone());
            if let Some(mgr) = self.lsp_manager.as_mut() {
                mgr.status_by_id.insert(id, msg);
            }
        } else {
            let msg = format!("{} installation already in progress", server);
            self.status_message = Some(msg.clone());
            if let Some(mgr) = self.lsp_manager.as_mut() {
                mgr.status_by_id.insert(id, msg);
            }
        }
    }

    pub(super) fn uninstall_lsp_server(&mut self, spec: &LspServerSpec) {
        self.lsp.stop_server(&spec.id);
        match self.installer.uninstall(spec) {
            Ok(()) => {
                let msg = format!("Uninstalled {}", spec.server);
                self.status_message = Some(msg.clone());
                if let Some(mgr) = self.lsp_manager.as_mut() {
                    mgr.refresh_cache();
                    mgr.status_by_id.insert(spec.id.clone(), msg);
                }
            }
            Err(err) => {
                self.status_message = Some(err.clone());
                if let Some(mgr) = self.lsp_manager.as_mut() {
                    mgr.status_by_id.insert(spec.id.clone(), err);
                }
            }
        }
    }

    pub(super) fn handle_lsp_manager_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Esc => {
                self.lsp_manager = None;
            }
            KeyCode::Char('m') | KeyCode::Char('M') if alt => {
                self.lsp_manager = None;
            }
            KeyCode::Char('e') | KeyCode::Char('E') if ctrl => {
                self.open_custom_lsp_config();
            }
            KeyCode::Up => {
                if let Some(mgr) = self.lsp_manager.as_mut() {
                    mgr.move_up();
                }
            }
            KeyCode::Down => {
                if let Some(mgr) = self.lsp_manager.as_mut() {
                    mgr.move_down();
                }
            }
            KeyCode::Enter => {
                if let Some(spec) = self.lsp_manager.as_ref().and_then(|m| m.selected_spec()) {
                    self.install_lsp_server(spec);
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') if ctrl => {
                if let Some(spec) = self.lsp_manager.as_ref().and_then(|m| m.selected_spec()) {
                    self.uninstall_lsp_server(&spec);
                }
            }
            KeyCode::Delete
                if self
                    .lsp_manager
                    .as_ref()
                    .is_some_and(|m| m.query.is_empty()) =>
            {
                if let Some(spec) = self.lsp_manager.as_ref().and_then(|m| m.selected_spec()) {
                    self.uninstall_lsp_server(&spec);
                }
            }
            KeyCode::Char('r') | KeyCode::Char('R') if ctrl => {
                match reload_registry() {
                    Ok(n) => {
                        self.lsp.clear_all_missing_cache();
                        self.status_message = Some(format!("Reloaded {} LSP servers", n));
                    }
                    Err(err) => {
                        self.status_message = Some(err);
                    }
                }
                if let Some(mgr) = self.lsp_manager.as_mut() {
                    mgr.refresh_cache();
                }
            }
            _ => {
                let action = if let Some(mgr) = self.lsp_manager.as_mut() {
                    apply_text_input_key(&mut mgr.query, key)
                } else {
                    TextInputAction::Ignored
                };
                match action {
                    TextInputAction::Changed => {
                        if let Some(mgr) = self.lsp_manager.as_mut() {
                            mgr.update_filter();
                        }
                    }
                    TextInputAction::RequestCopy(text) => self.set_clipboard(text),
                    TextInputAction::RequestCut(text) => {
                        self.set_clipboard(text);
                        if let Some(mgr) = self.lsp_manager.as_mut() {
                            mgr.update_filter();
                        }
                    }
                    TextInputAction::RequestPaste => {
                        let clip = self.get_clipboard();
                        if let Some(mgr) = self.lsp_manager.as_mut() {
                            mgr.insert_str(&clip);
                        }
                    }
                    TextInputAction::Moved | TextInputAction::Ignored => {}
                }
            }
        }
    }
}
