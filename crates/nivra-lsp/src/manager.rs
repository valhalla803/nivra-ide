use crate::client::LspClient;
use crate::protocol::normalize_abs_path;
use crate::registry::{find_server_binary, LspLanguage};
use crate::types::LspEvent;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const MISSING_BINARY_TTL: Duration = Duration::from_secs(30);

pub struct LspManager {
    root_dir: PathBuf,
    clients: HashMap<LspLanguage, LspClient>,
    versions: HashMap<PathBuf, i32>,
    missing_checked: HashMap<LspLanguage, Instant>,
    tx: Sender<LspEvent>,
    rx: Receiver<LspEvent>,
}

impl LspManager {
    pub fn new(root_dir: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            root_dir,
            clients: HashMap::new(),
            versions: HashMap::new(),
            missing_checked: HashMap::new(),
            tx,
            rx,
        }
    }

    pub fn clear_missing_cache(&mut self, lang: LspLanguage) {
        self.missing_checked.remove(&lang);
    }

    pub fn ensure_server(&mut self, lang: LspLanguage) -> bool {
        if let Some(client) = self.clients.get(&lang) {
            if client.is_alive() {
                return true;
            }
            // Drop and reap dead client before respawning.
            self.clients.remove(&lang);
            self.versions
                .retain(|path, _| LspLanguage::from_path(path) != Some(lang));
        }

        if let Some(checked_at) = self.missing_checked.get(&lang) {
            if checked_at.elapsed() < MISSING_BINARY_TTL {
                return false;
            }
        }

        let Some(binary) = find_server_binary(lang) else {
            self.missing_checked.insert(lang, Instant::now());
            return false;
        };
        self.missing_checked.remove(&lang);

        match LspClient::spawn(lang, &binary, &self.root_dir, self.tx.clone()) {
            Ok(client) => {
                self.clients.insert(lang, client);
                true
            }
            Err(message) => {
                let _ = self.tx.send(LspEvent::ServerError { lang, message });
                false
            }
        }
    }

    pub fn open_document(&mut self, path: &Path, text: &str) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if !self.ensure_server(lang) {
            return;
        }
        let Some(client) = self.clients.get(&lang) else {
            return;
        };
        if !client.is_ready() {
            return;
        }

        let key = canonical_key(path);
        if let Some(version) = self.versions.get_mut(&key) {
            *version += 1;
            client.did_change(path, *version, text);
        } else {
            self.versions.insert(key, 1);
            client.did_open(path, lang, 1, text);
        }
        client.request_diagnostics(path);
    }

    pub fn change_document(&mut self, path: &Path, text: &str) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if !self.ensure_server(lang) {
            return;
        }
        let Some(client) = self.clients.get(&lang) else {
            return;
        };
        if !client.is_ready() {
            return;
        }

        let key = canonical_key(path);
        if let Some(version) = self.versions.get_mut(&key) {
            *version += 1;
            client.did_change(path, *version, text);
        } else {
            self.versions.insert(key, 1);
            client.did_open(path, lang, 1, text);
        }
        client.request_diagnostics(path);
    }

    pub fn save_document(&mut self, path: &Path, text: &str) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if !self.ensure_server(lang) {
            return;
        }
        if let Some(client) = self.clients.get(&lang) {
            if client.is_ready() {
                let key = canonical_key(path);
                if !self.versions.contains_key(&key) {
                    self.versions.insert(key, 1);
                    client.did_open(path, lang, 1, text);
                }
                client.did_save(path, text);
                client.request_diagnostics(path);
            }
        }
    }

    pub fn close_document(&mut self, path: &Path) {
        let key = canonical_key(path);
        let was_open = self.versions.remove(&key).is_some();
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if was_open {
            if let Some(client) = self.clients.get(&lang) {
                if client.is_ready() {
                    client.did_close(path);
                }
            }
        }
    }

    pub fn request_diagnostics(&self, path: &Path) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&lang) {
            client.request_diagnostics(path);
        }
    }

    pub fn poll_events(&mut self) -> Vec<LspEvent> {
        let events: Vec<LspEvent> = self.rx.try_iter().collect();
        for ev in &events {
            if let LspEvent::ServerError { lang, .. } = ev {
                // Drop dead server immediately so it is reaped (no zombie) and can restart cleanly.
                if self.clients.get(lang).is_some_and(|c| !c.is_alive()) {
                    self.clients.remove(lang);
                    self.versions
                        .retain(|path, _| LspLanguage::from_path(path) != Some(*lang));
                }
            }
        }
        events
    }

    pub fn request_completion(&self, path: &Path, line: usize, col: usize, seq: u64) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&lang) {
            client.request_completion(path, line, col, seq);
        }
    }

    pub fn request_definition(&self, path: &Path, line: usize, col: usize, seq: u64) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&lang) {
            client.request_definition(path, line, col, seq);
        }
    }

    pub fn request_hover(&self, path: &Path, line: usize, col: usize, seq: u64) {
        let Some(lang) = LspLanguage::from_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&lang) {
            client.request_hover(path, line, col, seq);
        }
    }
}

fn canonical_key(path: &Path) -> PathBuf {
    normalize_abs_path(path)
}
