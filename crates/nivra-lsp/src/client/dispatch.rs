use super::parse::{
    parse_completions, parse_definition, parse_diagnostic_items, parse_hover,
    parse_publish_diagnostics,
};
use super::PendingRequest;
use crate::types::LspEvent;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_incoming(
    server_id: &str,
    msg: &Value,
    writer_tx: &Sender<Value>,
    ready: &Arc<AtomicBool>,
    alive: &Arc<AtomicBool>,
    supports_pull: &Arc<AtomicBool>,
    pending: &Arc<Mutex<HashMap<i64, PendingRequest>>>,
    event_tx: &Sender<LspEvent>,
) {
    if msg.get("method").is_none() {
        handle_response(
            server_id,
            msg,
            writer_tx,
            ready,
            alive,
            supports_pull,
            pending,
            event_tx,
        );
        return;
    }

    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        return;
    };

    // Acknowledge server-to-client requests so the language server does not stall.
    if let Some(id) = msg.get("id") {
        let result = match method {
            "workspace/configuration" => {
                let count = msg
                    .pointer("/params/items")
                    .and_then(Value::as_array)
                    .map(|a| a.len())
                    .unwrap_or(0);
                Value::Array(vec![json!({}); count])
            }
            _ => Value::Null,
        };

        let reply = json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result
        });
        let _ = writer_tx.send(reply);

        if method == "workspace/diagnostic/refresh" {
            let _ = event_tx.send(LspEvent::DiagnosticRefresh {
                id: server_id.to_string(),
            });
        }
        return;
    }

    match method {
        "textDocument/publishDiagnostics" => {
            if let Some(params) = msg.get("params") {
                if let Some((path, items)) = parse_publish_diagnostics(params) {
                    let _ = event_tx.send(LspEvent::Diagnostics { path, items });
                }
            }
        }
        "$/progress" => handle_progress(server_id, msg, event_tx),
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_response(
    server_id: &str,
    msg: &Value,
    writer_tx: &Sender<Value>,
    ready: &Arc<AtomicBool>,
    alive: &Arc<AtomicBool>,
    supports_pull: &Arc<AtomicBool>,
    pending: &Arc<Mutex<HashMap<i64, PendingRequest>>>,
    event_tx: &Sender<LspEvent>,
) {
    let Some(id) = msg.get("id").and_then(Value::as_i64) else {
        return;
    };

    if id == 1 {
        if msg.get("result").is_some() {
            let has_pull = msg
                .pointer("/result/capabilities/diagnosticProvider")
                .is_some_and(|v| !v.is_null() && *v != Value::Bool(false));
            supports_pull.store(has_pull, Ordering::Release);

            let initialized = json!({
                "jsonrpc": "2.0",
                "method": "initialized",
                "params": {}
            });
            let _ = writer_tx.send(initialized);
            ready.store(true, Ordering::Release);
            let _ = event_tx.send(LspEvent::ServerStarted {
                id: server_id.to_string(),
            });
        } else if let Some(err) = msg.get("error") {
            let err_msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("initialize failed")
                .to_string();
            ready.store(false, Ordering::Release);
            alive.store(false, Ordering::Release);
            let _ = event_tx.send(LspEvent::ServerError {
                id: server_id.to_string(),
                message: err_msg,
            });
        }
        return;
    }

    let req = pending.lock().ok().and_then(|mut map| map.remove(&id));
    match req {
        Some(PendingRequest::Diagnostics(path)) => {
            if let Some(raw_items) = msg.pointer("/result/items").and_then(Value::as_array) {
                let items = parse_diagnostic_items(raw_items);
                let _ = event_tx.send(LspEvent::PullDiagnostics { path, items });
            }
        }
        Some(PendingRequest::Completion { path, seq }) => {
            let items = msg
                .get("result")
                .map(parse_completions)
                .unwrap_or_default();
            let _ = event_tx.send(LspEvent::Completions { path, seq, items });
        }
        Some(PendingRequest::Definition { seq }) => {
            let target = msg.get("result").and_then(parse_definition);
            let _ = event_tx.send(LspEvent::Definition { seq, target });
        }
        Some(PendingRequest::Hover { seq, line, col }) => {
            let info = msg.get("result").and_then(|r| parse_hover(r, line, col));
            let _ = event_tx.send(LspEvent::Hover { seq, info });
        }
        None => {}
    }
}

fn handle_progress(server_id: &str, msg: &Value, event_tx: &Sender<LspEvent>) {
    let Some(value) = msg.pointer("/params/value") else {
        return;
    };
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "begin" | "report" => {
            let title = value.get("title").and_then(Value::as_str).unwrap_or("");
            let detail = value.get("message").and_then(Value::as_str).unwrap_or("");
            let text = match (title.is_empty(), detail.is_empty()) {
                (false, false) => format!("{}: {}", title, detail),
                (false, true) => title.to_string(),
                (true, false) => detail.to_string(),
                (true, true) => String::new(),
            };
            if !text.is_empty() {
                let _ = event_tx.send(LspEvent::Progress {
                    id: server_id.to_string(),
                    message: Some(text),
                });
            }
        }
        "end" => {
            let _ = event_tx.send(LspEvent::Progress {
                id: server_id.to_string(),
                message: None,
            });
            let _ = event_tx.send(LspEvent::DiagnosticRefresh {
                id: server_id.to_string(),
            });
        }
        _ => {}
    }
}
