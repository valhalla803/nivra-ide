use serde_json::Value;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

const MAX_CONTENT_LENGTH: usize = 64 * 1024 * 1024; // 64 MiB

pub fn write_message<W: Write>(writer: &mut W, payload: &Value) -> io::Result<()> {
    let body = serde_json::to_string(payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body)?;
    writer.flush()
}

pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Value>> {
    let mut content_length: Option<usize> = None;
    let mut header = String::new();
    let mut saw_header = false;

    loop {
        header.clear();
        let bytes = reader.read_line(&mut header)?;
        if bytes == 0 {
            return Ok(None);
        }

        let trimmed = header.trim();
        if trimmed.is_empty() {
            if !saw_header {
                // Skip stray blank lines before headers instead of treating as EOF.
                continue;
            }
            break;
        }

        saw_header = true;
        if let Some((key, val)) = trimmed.split_once(':') {
            if key.eq_ignore_ascii_case("Content-Length") {
                content_length = val.trim().parse::<usize>().ok();
            }
        }
    }

    let Some(len) = content_length else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Missing Content-Length header",
        ));
    };

    if len > MAX_CONTENT_LENGTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Content-Length {} exceeds limit", len),
        ));
    }

    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;

    let value: Value = serde_json::from_slice(&buf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(value))
}

pub fn normalize_abs_path(path: &Path) -> PathBuf {
    if let Ok(canon) = path.canonicalize() {
        return canon;
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    if let (Some(parent), Some(name)) = (abs.parent(), abs.file_name()) {
        if let Ok(canon_parent) = parent.canonicalize() {
            return canon_parent.join(name);
        }
    }
    abs
}

pub fn path_to_uri(path: &Path) -> String {
    let abs = normalize_abs_path(path);
    let mut raw = abs.to_string_lossy().to_string();

    // Strip Windows verbatim prefix `\\?\` and normalize backslashes.
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        raw = stripped.to_string();
    }
    raw = raw.replace('\\', "/");

    let encoded = percent_encode_path(&raw);
    if encoded.starts_with('/') {
        format!("file://{}", encoded)
    } else {
        format!("file:///{}", encoded)
    }
}

pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let stripped = uri.strip_prefix("file://")?;
    let mut decoded = percent_decode(stripped);

    // Handle Windows file URIs like `file:///C:/foo/bar.rs` -> `C:/foo/bar.rs`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        decoded.remove(0);
    }

    let path = PathBuf::from(decoded);
    Some(normalize_abs_path(&path))
}

/// Convert a Rust Unicode `char` column offset on `line` to an LSP UTF-16 code unit offset.
pub fn char_col_to_utf16(line: &str, char_col: usize) -> usize {
    line.chars()
        .take(char_col)
        .map(char::len_utf16)
        .sum()
}

/// Convert an LSP UTF-16 code unit offset on `line` to a Rust Unicode `char` column offset.
pub fn utf16_col_to_char(line: &str, utf16_col: usize) -> usize {
    let mut u16_acc = 0usize;
    let mut char_idx = 0usize;
    for ch in line.chars() {
        let w = ch.len_utf16();
        if u16_acc + w > utf16_col {
            break;
        }
        u16_acc += w;
        char_idx += 1;
    }
    char_idx
}

fn percent_encode_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let keep = b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).to_string()
}
