use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub struct EmbeddedTerminal {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    parser: Arc<Mutex<vt100::Parser>>,
    exited: Arc<AtomicBool>,
    rows: u16,
    cols: u16,
    scroll_offset: usize,
}

impl Drop for EmbeddedTerminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl EmbeddedTerminal {
    pub fn spawn(cwd: &Path, rows: u16, cols: u16) -> Result<Self, String> {
        let rows = rows.max(2);
        let cols = cols.max(10);

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;

        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        let mut cmd = CommandBuilder::new(shell);
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn shell: {}", e))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 2000)));
        let exited = Arc::new(AtomicBool::new(false));

        let reader_parser = Arc::clone(&parser);
        let reader_exited = Arc::clone(&exited);

        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => {
                        reader_exited.store(true, Ordering::Release);
                        break;
                    }
                    Ok(n) => {
                        if let Ok(mut p) = reader_parser.lock() {
                            p.process(&buf[..n]);
                        }
                    }
                }
            }
        });

        Ok(Self {
            master: pair.master,
            child,
            writer,
            parser,
            exited,
            rows,
            cols,
            scroll_offset: 0,
        })
    }

    pub fn is_exited(&self) -> bool {
        self.exited.load(Ordering::Acquire)
    }

    pub fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    pub fn scroll_up(&mut self, lines: usize) {
        if let Ok(mut p) = self.parser.lock() {
            let target = self.scroll_offset.saturating_add(lines);
            p.set_scrollback(target);
            self.scroll_offset = p.screen().scrollback();
        }
    }

    pub fn scroll_down(&mut self, lines: usize) {
        if let Ok(mut p) = self.parser.lock() {
            let target = self.scroll_offset.saturating_sub(lines);
            p.set_scrollback(target);
            self.scroll_offset = p.screen().scrollback();
        }
    }

    pub fn reset_scrollback(&mut self) {
        if self.scroll_offset > 0 {
            if let Ok(mut p) = self.parser.lock() {
                p.set_scrollback(0);
            }
            self.scroll_offset = 0;
        }
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(2);
        let cols = cols.max(10);
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(rows, cols);
            self.scroll_offset = p.screen().scrollback();
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.reset_scrollback();
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    pub fn paste_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.reset_scrollback();
        let bracketed = self
            .parser
            .lock()
            .ok()
            .map(|p| p.screen().bracketed_paste())
            .unwrap_or(false);

        if bracketed {
            // Strip any embedded bracketed-paste end sequence to prevent escape injection
            let sanitized = text.replace("\x1b[201~", "");
            let mut payload = Vec::with_capacity(sanitized.len() + 12);
            payload.extend_from_slice(b"\x1b[200~");
            payload.extend_from_slice(sanitized.as_bytes());
            payload.extend_from_slice(b"\x1b[201~");
            self.write_bytes(&payload);
        } else {
            self.write_bytes(text.as_bytes());
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);

        // Shift+PageUp / Shift+PageDown control local scrollback
        if shift && !ctrl && !alt {
            match key.code {
                KeyCode::PageUp => {
                    self.scroll_up(self.rows.saturating_sub(1).max(1) as usize);
                    return;
                }
                KeyCode::PageDown => {
                    self.scroll_down(self.rows.saturating_sub(1).max(1) as usize);
                    return;
                }
                _ => {}
            }
        }

        let app_cursor = self
            .parser
            .lock()
            .ok()
            .map(|p| p.screen().application_cursor())
            .unwrap_or(false);

        let mod_param = xterm_modifier_param(shift, alt, ctrl);

        let seq: Option<Vec<u8>> = match key.code {
            KeyCode::Enter => {
                if alt {
                    Some(b"\x1b\r".to_vec())
                } else {
                    Some(vec![b'\r'])
                }
            }
            KeyCode::Backspace => {
                if alt {
                    Some(b"\x1b\x7f".to_vec())
                } else if ctrl {
                    Some(vec![0x08])
                } else {
                    Some(vec![0x7f])
                }
            }
            KeyCode::Tab => Some(vec![b'\t']),
            KeyCode::BackTab => Some(b"\x1b[Z".to_vec()),
            KeyCode::Esc => Some(vec![0x1b]),
            KeyCode::Up => Some(encode_cursor_key(b'A', app_cursor, mod_param)),
            KeyCode::Down => Some(encode_cursor_key(b'B', app_cursor, mod_param)),
            KeyCode::Right => Some(encode_cursor_key(b'C', app_cursor, mod_param)),
            KeyCode::Left => Some(encode_cursor_key(b'D', app_cursor, mod_param)),
            KeyCode::Home => Some(encode_cursor_key(b'H', app_cursor, mod_param)),
            KeyCode::End => Some(encode_cursor_key(b'F', app_cursor, mod_param)),
            KeyCode::Insert => Some(encode_tilde_key(2, mod_param)),
            KeyCode::Delete => Some(encode_tilde_key(3, mod_param)),
            KeyCode::PageUp => Some(encode_tilde_key(5, mod_param)),
            KeyCode::PageDown => Some(encode_tilde_key(6, mod_param)),
            KeyCode::F(n) => encode_fn_key(n, mod_param),
            KeyCode::Char(c) if ctrl => {
                let code = match c.to_ascii_lowercase() {
                    'a'..='z' => Some((c.to_ascii_lowercase() as u8) - b'a' + 1),
                    ' ' | '@' | '2' => Some(0x00),
                    '[' | '3' => Some(0x1b),
                    '\\' | '4' => Some(0x1c),
                    ']' | '5' => Some(0x1d),
                    '^' | '6' => Some(0x1e),
                    '_' | '/' | '7' => Some(0x1f),
                    '8' => Some(0x7f),
                    _ => None,
                };
                code.map(|b| if alt { vec![0x1b, b] } else { vec![b] })
            }
            KeyCode::Char(c) if alt => {
                let mut bytes = vec![0x1b];
                let mut buf = [0u8; 4];
                bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                Some(bytes)
            }
            KeyCode::Char(c) => {
                let mut buf = [0u8; 4];
                Some(c.encode_utf8(&mut buf).as_bytes().to_vec())
            }
            _ => None,
        };

        if let Some(bytes) = seq {
            self.write_bytes(&bytes);
        }
    }

    pub fn with_screen<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&vt100::Screen) -> R,
    {
        self.parser.lock().ok().map(|p| f(p.screen()))
    }
}

fn xterm_modifier_param(shift: bool, alt: bool, ctrl: bool) -> Option<u8> {
    let mut m = 1u8;
    if shift {
        m += 1;
    }
    if alt {
        m += 2;
    }
    if ctrl {
        m += 4;
    }
    if m > 1 {
        Some(m)
    } else {
        None
    }
}

fn encode_cursor_key(letter: u8, app_cursor: bool, mod_param: Option<u8>) -> Vec<u8> {
    if let Some(m) = mod_param {
        format!("\x1b[1;{}{}", m, letter as char).into_bytes()
    } else if app_cursor {
        vec![0x1b, b'O', letter]
    } else {
        vec![0x1b, b'[', letter]
    }
}

fn encode_tilde_key(num: u8, mod_param: Option<u8>) -> Vec<u8> {
    if let Some(m) = mod_param {
        format!("\x1b[{};{}~", num, m).into_bytes()
    } else {
        format!("\x1b[{}~", num).into_bytes()
    }
}

fn encode_fn_key(n: u8, mod_param: Option<u8>) -> Option<Vec<u8>> {
    match n {
        1 => Some(encode_cursor_key(b'P', true, mod_param)),
        2 => Some(encode_cursor_key(b'Q', true, mod_param)),
        3 => Some(encode_cursor_key(b'R', true, mod_param)),
        4 => Some(encode_cursor_key(b'S', true, mod_param)),
        5 => Some(encode_tilde_key(15, mod_param)),
        6 => Some(encode_tilde_key(17, mod_param)),
        7 => Some(encode_tilde_key(18, mod_param)),
        8 => Some(encode_tilde_key(19, mod_param)),
        9 => Some(encode_tilde_key(20, mod_param)),
        10 => Some(encode_tilde_key(21, mod_param)),
        11 => Some(encode_tilde_key(23, mod_param)),
        12 => Some(encode_tilde_key(24, mod_param)),
        _ => None,
    }
}
