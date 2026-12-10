use super::App;
use std::io::Write;
use std::process::{Command, Stdio};

impl App {
    pub(super) fn set_clipboard(&mut self, text: String) {
        self.fallback_clipboard = text.clone();

        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if write_to_command("wl-copy", &[], &text) {
                return;
            }
        }
        if std::env::var_os("DISPLAY").is_some() {
            if write_to_command("xclip", &["-selection", "clipboard"], &text)
                || write_to_command("xsel", &["--clipboard", "--input"], &text)
            {
                return;
            }
        }
        if let Some(cb) = self.clipboard.as_mut() {
            let _ = cb.set_text(text);
        }
    }

    pub(super) fn get_clipboard(&mut self) -> String {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Some(text) = read_from_command("wl-paste", &["--no-newline"]) {
                return text;
            }
        }
        if std::env::var_os("DISPLAY").is_some() {
            if let Some(text) = read_from_command("xclip", &["-selection", "clipboard", "-o"])
                .or_else(|| read_from_command("xsel", &["--clipboard", "--output"]))
            {
                return text;
            }
        }
        if let Some(cb) = self.clipboard.as_mut() {
            if let Ok(text) = cb.get_text() {
                return text;
            }
        }
        self.fallback_clipboard.clone()
    }
}

fn write_to_command(bin: &str, args: &[&str], text: &str) -> bool {
    let Ok(mut child) = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };

    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(text.as_bytes()).is_err() {
            return false;
        }
    }
    child.wait().is_ok_and(|s| s.success())
}

fn read_from_command(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        None
    }
}
