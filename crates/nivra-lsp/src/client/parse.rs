use crate::protocol::uri_to_path;
use crate::types::{
    CompletionItem, CompletionKind, Diagnostic, DiagnosticSeverity, HoverInfo, LocationTarget,
};
use serde_json::Value;
use std::path::PathBuf;

pub(super) fn parse_completions(result: &Value) -> Vec<CompletionItem> {
    let raw_items = if let Some(arr) = result.as_array() {
        arr
    } else if let Some(arr) = result.get("items").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };

    let mut out = Vec::with_capacity(raw_items.len().min(100));
    for item in raw_items.iter().take(100) {
        let Some(label) = item.get("label").and_then(Value::as_str) else {
            continue;
        };

        let raw_insert = item
            .pointer("/textEdit/newText")
            .and_then(Value::as_str)
            .or_else(|| item.get("insertText").and_then(Value::as_str))
            .unwrap_or(label);

        let insert_text = strip_snippet_markers(raw_insert);
        let filter_text = item
            .get("filterText")
            .and_then(Value::as_str)
            .unwrap_or(label)
            .to_string();
        let detail = item
            .get("detail")
            .and_then(Value::as_str)
            .map(|s| s.lines().next().unwrap_or("").to_string())
            .filter(|s| !s.is_empty());
        let kind = item
            .get("kind")
            .and_then(Value::as_u64)
            .map(CompletionKind::from_lsp)
            .unwrap_or(CompletionKind::Other);

        out.push(CompletionItem {
            label: label.to_string(),
            insert_text,
            filter_text,
            detail,
            kind,
        });
    }
    out
}

fn strip_snippet_markers(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            match chars.peek() {
                Some('0'..='9') => {
                    while matches!(chars.peek(), Some('0'..='9')) {
                        chars.next();
                    }
                    continue;
                }
                Some('{') => {
                    chars.next();
                    let mut depth = 1usize;
                    while let Some(ch) = chars.next() {
                        if ch == '{' {
                            depth += 1;
                        } else if ch == '}' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out
}

pub(super) fn parse_publish_diagnostics(params: &Value) -> Option<(PathBuf, Vec<Diagnostic>)> {
    let uri = params.get("uri")?.as_str()?;
    let path = uri_to_path(uri)?;
    let raw_items = params.get("diagnostics")?.as_array()?;
    Some((path, parse_diagnostic_items(raw_items)))
}

pub(super) fn parse_diagnostic_items(raw_items: &[Value]) -> Vec<Diagnostic> {
    let mut items = Vec::with_capacity(raw_items.len());
    for item in raw_items {
        let Some(start_line) = item.pointer("/range/start/line").and_then(Value::as_u64) else {
            continue;
        };
        let Some(start_col) = item.pointer("/range/start/character").and_then(Value::as_u64)
        else {
            continue;
        };
        let end_line = item
            .pointer("/range/end/line")
            .and_then(Value::as_u64)
            .unwrap_or(start_line) as usize;
        let end_col = item
            .pointer("/range/end/character")
            .and_then(Value::as_u64)
            .unwrap_or(start_col + 1) as usize;
        let severity = item
            .get("severity")
            .and_then(Value::as_u64)
            .map(DiagnosticSeverity::from_lsp)
            .unwrap_or(DiagnosticSeverity::Error);
        let message = item
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let source = item
            .get("source")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        items.push(Diagnostic {
            start_line: start_line as usize,
            start_col: start_col as usize,
            end_line,
            end_col,
            severity,
            message,
            source,
        });
    }

    items.sort_by_key(|d| (d.start_line, d.start_col, d.severity));
    items
}

pub(super) fn parse_definition(result: &Value) -> Option<LocationTarget> {
    if result.is_null() {
        return None;
    }
    let first = if let Some(arr) = result.as_array() {
        arr.first()?
    } else {
        result
    };

    // Supports both Location (`uri` + `range`) and LocationLink (`targetUri` + `targetSelectionRange`).
    let uri = first
        .get("uri")
        .or_else(|| first.get("targetUri"))
        .and_then(Value::as_str)?;
    let path = uri_to_path(uri)?;

    let line = first
        .pointer("/range/start/line")
        .or_else(|| first.pointer("/targetSelectionRange/start/line"))
        .or_else(|| first.pointer("/targetRange/start/line"))
        .and_then(Value::as_u64)? as usize;
    let col = first
        .pointer("/range/start/character")
        .or_else(|| first.pointer("/targetSelectionRange/start/character"))
        .or_else(|| first.pointer("/targetRange/start/character"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    Some(LocationTarget { path, line, col })
}

pub(super) fn parse_hover(result: &Value, line: usize, col: usize) -> Option<HoverInfo> {
    if result.is_null() {
        return None;
    }
    let contents_val = result.get("contents")?;
    let raw = extract_hover_text(contents_val);
    let clean: String = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .take(10)
        .collect::<Vec<_>>()
        .join("\n");

    if clean.is_empty() {
        None
    } else {
        Some(HoverInfo {
            contents: clean,
            line,
            col,
        })
    }
}

fn extract_hover_text(val: &Value) -> String {
    if let Some(s) = val.as_str() {
        return s.to_string();
    }
    if let Some(obj) = val.as_object() {
        if let Some(v) = obj.get("value").and_then(Value::as_str) {
            return v.to_string();
        }
    }
    if let Some(arr) = val.as_array() {
        return arr
            .iter()
            .map(extract_hover_text)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
    }
    String::new()
}
