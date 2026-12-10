use crate::client::LspClient;
use crate::protocol::normalize_abs_path;
use crate::registry::{find_server_binary, find_spec_for_path, LspServerSpec};
use crate::types::LspEvent;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const MISSING_BINARY_TTL: Duration = Duration::from_secs(30);

pub struct LspManager {
    root_dir: PathBuf,
    clients: HashMap<String, LspClient>,
    versions: HashMap<PathBuf, i32>,
    missing_checked: HashMap<String, Instant>,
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

    pub fn clear_missing_cache(&mut self, id: &str) {
        self.missing_checked.remove(id);
    }

    pub fn clear_all_missing_cache(&mut self) {
        self.missing_checked.clear();
    }

    pub fn stop_server(&mut self, id: &str) {
        self.clients.remove(id);
        self.versions
            .retain(|path, _| find_spec_for_path(path).is_none_or(|s| s.id != id));
        self.missing_checked.remove(id);
    }

    pub fn ensure_server(&mut self, spec: &LspServerSpec) -> bool {
        if let Some(client) = self.clients.get(&spec.id) {
            if client.is_alive() {
                return true;
            }
            // Drop and reap dead client before respawning.
            self.clients.remove(&spec.id);
            let target_id = spec.id.as_str();
            self.versions
                .retain(|path, _| find_spec_for_path(path).is_none_or(|s| s.id != target_id));
        }

        if let Some(checked_at) = self.missing_checked.get(&spec.id) {
            if checked_at.elapsed() < MISSING_BINARY_TTL {
                return false;
            }
        }

        let Some(binary) = find_server_binary(spec) else {
            self.missing_checked.insert(spec.id.clone(), Instant::now());
            return false;
        };
        self.missing_checked.remove(&spec.id);

        match LspClient::spawn(spec, &binary, &self.root_dir, self.tx.clone()) {
            Ok(client) => {
                self.clients.insert(spec.id.clone(), client);
                true
            }
            Err(message) => {
                let _ = self.tx.send(LspEvent::ServerError {
                    id: spec.id.clone(),
                    message,
                });
                false
            }
        }
    }

    pub fn open_document(&mut self, path: &Path, text: &str) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if !self.ensure_server(&spec) {
            return;
        }
        let Some(client) = self.clients.get(&spec.id) else {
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
            client.did_open(path, &spec, 1, text);
        }
        client.request_diagnostics(path);
    }

    pub fn change_document(&mut self, path: &Path, text: &str) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if !self.ensure_server(&spec) {
            return;
        }
        let Some(client) = self.clients.get(&spec.id) else {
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
            client.did_open(path, &spec, 1, text);
        }
        client.request_diagnostics(path);
    }

    pub fn save_document(&mut self, path: &Path, text: &str) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if !self.ensure_server(&spec) {
            return;
        }
        if let Some(client) = self.clients.get(&spec.id) {
            if client.is_ready() {
                let key = canonical_key(path);
                if !self.versions.contains_key(&key) {
                    self.versions.insert(key, 1);
                    client.did_open(path, &spec, 1, text);
                }
                client.did_save(path, text);
                client.request_diagnostics(path);
            }
        }
    }

    pub fn close_document(&mut self, path: &Path) {
        let key = canonical_key(path);
        let was_open = self.versions.remove(&key).is_some();
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if was_open {
            if let Some(client) = self.clients.get(&spec.id) {
                if client.is_ready() {
                    client.did_close(path);
                }
            }
        }
    }

    pub fn request_diagnostics(&self, path: &Path) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&spec.id) {
            client.request_diagnostics(path);
        }
    }

    pub fn poll_events(&mut self) -> Vec<LspEvent> {
        let events: Vec<LspEvent> = self.rx.try_iter().collect();
        for ev in &events {
            if let LspEvent::ServerError { id, .. } = ev {
                if self.clients.get(id).is_some_and(|c| !c.is_alive()) {
                    self.clients.remove(id);
                    let target_id = id.as_str();
                    self.versions.retain(|path, _| {
                        find_spec_for_path(path).is_none_or(|s| s.id != target_id)
                    });
                }
            }
        }
        events
    }

    pub fn request_completion(&self, path: &Path, line: usize, col: usize, seq: u64) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&spec.id) {
            client.request_completion(path, line, col, seq);
        }
    }

    pub fn request_definition(&self, path: &Path, line: usize, col: usize, seq: u64) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&spec.id) {
            client.request_definition(path, line, col, seq);
        }
    }

    pub fn request_hover(&self, path: &Path, line: usize, col: usize, seq: u64) {
        let Some(spec) = find_spec_for_path(path) else {
            return;
        };
        if let Some(client) = self.clients.get(&spec.id) {
            client.request_hover(path, line, col, seq);
        }
    }
}

fn canonical_key(path: &Path) -> PathBuf {
    normalize_abs_path(path)
}
