mod dispatch;
mod parse;

use dispatch::handle_incoming;

use crate::protocol::{normalize_abs_path, path_to_uri, read_message, write_message};
use crate::registry::LspServerSpec;
use crate::types::LspEvent;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

enum PendingRequest {
    Diagnostics(PathBuf),
    Completion { path: PathBuf, seq: u64 },
    Definition { seq: u64 },
    Hover { seq: u64, line: usize, col: usize },
}

pub struct LspClient {
    child: Child,
    writer_tx: Sender<Value>,
    next_id: AtomicI64,
    ready: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    supports_pull: Arc<AtomicBool>,
    shutting_down: Arc<AtomicBool>,
    pending: Arc<Mutex<HashMap<i64, PendingRequest>>>,
}

impl LspClient {
    pub fn spawn(
        spec: &LspServerSpec,
        binary: &Path,
        root_dir: &Path,
        event_tx: Sender<LspEvent>,
    ) -> Result<Self, String> {
        let server_id = spec.id.clone();
        let mut child = Command::new(binary)
            .args(&spec.args)
            .current_dir(root_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to spawn {}: {}", spec.server, e))?;

        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open LSP stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open LSP stdout".to_string())?;

        let (writer_tx, writer_rx) = mpsc::channel::<Value>();
        let ready = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicBool::new(true));
        let supports_pull = Arc::new(AtomicBool::new(false));
        let shutting_down = Arc::new(AtomicBool::new(false));
        let pending = Arc::new(Mutex::new(HashMap::new()));

        // Dedicated writer thread prevents UI freezes and bidirectional pipe deadlocks.
        let writer_alive = Arc::clone(&alive);
        thread::spawn(move || {
            for msg in writer_rx {
                if write_message(&mut stdin, &msg).is_err() {
                    writer_alive.store(false, Ordering::Release);
                    break;
                }
            }
        });

        let reader_tx = writer_tx.clone();
        let reader_ready = Arc::clone(&ready);
        let reader_alive = Arc::clone(&alive);
        let reader_supports_pull = Arc::clone(&supports_pull);
        let reader_shutting_down = Arc::clone(&shutting_down);
        let reader_pending = Arc::clone(&pending);

        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                match read_message(&mut reader) {
                    Ok(Some(msg)) => {
                        handle_incoming(
                            &server_id,
                            &msg,
                            &reader_tx,
                            &reader_ready,
                            &reader_alive,
                            &reader_supports_pull,
                            &reader_pending,
                            &event_tx,
                        );
                    }
                    Ok(None) => break,
                    Err(err) => {
                        if !reader_shutting_down.load(Ordering::Acquire) {
                            let _ = event_tx.send(LspEvent::ServerError {
                                id: server_id.clone(),
                                message: format!("protocol error: {}", err),
                            });
                        }
                        break;
                    }
                }
            }
            reader_ready.store(false, Ordering::Release);
            reader_alive.store(false, Ordering::Release);
            if let Ok(mut map) = reader_pending.lock() {
                map.clear();
            }
            if !reader_shutting_down.load(Ordering::Acquire) {
                let _ = event_tx.send(LspEvent::ServerError {
                    id: server_id,
                    message: "server exited unexpectedly".to_string(),
                });
            }
        });

        let client = Self {
            child,
            writer_tx,
            next_id: AtomicI64::new(1),
            ready,
            alive,
            supports_pull,
            shutting_down,
            pending,
        };

        client.send_initialize(root_dir)?;
        Ok(client)
    }

    pub fn is_ready(&self) -> bool {
        self.alive.load(Ordering::Acquire) && self.ready.load(Ordering::Acquire)
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    fn send_initialize(&self, root_dir: &Path) -> Result<(), String> {
        let root_uri = path_to_uri(root_dir);
        let root_name = root_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("workspace");

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "initialize",
            "params": {
                "processId": std::process::id(),
                "clientInfo": { "name": "nivra", "version": "0.1.0" },
                "rootUri": root_uri,
                "workspaceFolders": [{ "uri": root_uri, "name": root_name }],
                "capabilities": {
                    "window": {
                        "workDoneProgress": true
                    },
                    "workspace": {
                        "configuration": true,
                        "diagnostics": {
                            "refreshSupport": true
                        }
                    },
                    "textDocument": {
                        "synchronization": {
                            "didSave": true,
                            "dynamicRegistration": false
                        },
                        "publishDiagnostics": {
                            "relatedInformation": false
                        },
                        "diagnostic": {
                            "dynamicRegistration": false
                        },
                        "completion": {
                            "completionItem": {
                                "snippetSupport": false
                            }
                        }
                    }
                }
            }
        });

        self.send(req)
    }

    pub fn did_open(&self, path: &Path, spec: &LspServerSpec, version: i32, text: &str) {
        if !self.is_ready() {
            return;
        }
        let msg = json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didOpen",
            "params": {
                "textDocument": {
                    "uri": path_to_uri(path),
                    "languageId": spec.language_id_for_path(path),
                    "version": version,
                    "text": text
                }
            }
        });
        let _ = self.send(msg);
    }

    pub fn did_change(&self, path: &Path, version: i32, text: &str) {
        if !self.is_ready() {
            return;
        }
        let msg = json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didChange",
            "params": {
                "textDocument": {
                    "uri": path_to_uri(path),
                    "version": version
                },
                "contentChanges": [{ "text": text }]
            }
        });
        let _ = self.send(msg);
    }

    pub fn did_save(&self, path: &Path, text: &str) {
        if !self.is_ready() {
            return;
        }
        let msg = json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didSave",
            "params": {
                "textDocument": { "uri": path_to_uri(path) },
                "text": text
            }
        });
        let _ = self.send(msg);
    }

    pub fn did_close(&self, path: &Path) {
        if !self.is_ready() {
            return;
        }
        let msg = json!({
            "jsonrpc": "2.0",
            "method": "textDocument/didClose",
            "params": {
                "textDocument": { "uri": path_to_uri(path) }
            }
        });
        let _ = self.send(msg);
    }

    pub fn request_diagnostics(&self, path: &Path) {
        if !self.is_ready() || !self.supports_pull.load(Ordering::Acquire) {
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let key = normalize_abs_path(path);
        if let Ok(mut map) = self.pending.lock() {
            map.insert(id, PendingRequest::Diagnostics(key));
        }
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "textDocument/diagnostic",
            "params": {
                "textDocument": { "uri": path_to_uri(path) }
            }
        });
        if self.send(req).is_err() {
            if let Ok(mut map) = self.pending.lock() {
                map.remove(&id);
            }
        }
    }

    pub fn request_completion(&self, path: &Path, line: usize, col: usize, seq: u64) {
        if !self.is_ready() {
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let key = normalize_abs_path(path);
        if let Ok(mut map) = self.pending.lock() {
            map.insert(id, PendingRequest::Completion { path: key, seq });
        }
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "textDocument/completion",
            "params": {
                "textDocument": { "uri": path_to_uri(path) },
                "position": { "line": line, "character": col }
            }
        });
        if self.send(req).is_err() {
            if let Ok(mut map) = self.pending.lock() {
                map.remove(&id);
            }
        }
    }

    pub fn request_definition(&self, path: &Path, line: usize, col: usize, seq: u64) {
        if !self.is_ready() {
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut map) = self.pending.lock() {
            map.insert(id, PendingRequest::Definition { seq });
        }
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "textDocument/definition",
            "params": {
                "textDocument": { "uri": path_to_uri(path) },
                "position": { "line": line, "character": col }
            }
        });
        if self.send(req).is_err() {
            if let Ok(mut map) = self.pending.lock() {
                map.remove(&id);
            }
        }
    }

    pub fn request_hover(&self, path: &Path, line: usize, col: usize, seq: u64) {
        if !self.is_ready() {
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut map) = self.pending.lock() {
            map.insert(id, PendingRequest::Hover { seq, line, col });
        }
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "textDocument/hover",
            "params": {
                "textDocument": { "uri": path_to_uri(path) },
                "position": { "line": line, "character": col }
            }
        });
        if self.send(req).is_err() {
            if let Ok(mut map) = self.pending.lock() {
                map.remove(&id);
            }
        }
    }

    fn send(&self, payload: Value) -> Result<(), String> {
        self.writer_tx
            .send(payload)
            .map_err(|_| "LSP writer channel closed".to_string())
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        self.shutting_down.store(true, Ordering::Release);
        self.ready.store(false, Ordering::Release);
        self.alive.store(false, Ordering::Release);
        let shutdown = json!({
            "jsonrpc": "2.0",
            "id": self.next_id.fetch_add(1, Ordering::Relaxed),
            "method": "shutdown",
            "params": null
        });
        let _ = self.send(shutdown);
        let _ = self.send(json!({ "jsonrpc": "2.0", "method": "exit" }));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
