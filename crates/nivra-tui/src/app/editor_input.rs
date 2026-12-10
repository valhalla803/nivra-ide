use super::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

impl App {
    pub(super) fn handle_editor_key(&mut self, key: KeyEvent) {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        // Allow scrolling or dismissing an active hover popup before clearing it
        if self.hover.is_some() {
            match key.code {
                KeyCode::Esc => {
                    self.hover = None;
                    self.hover_scroll = 0;
                    self.invalidate_lsp_requests();
                    return;
                }
                KeyCode::PageDown if !ctrl && !alt => {
                    self.hover_scroll = self.hover_scroll.saturating_add(5);
                    return;
                }
                KeyCode::PageUp if !ctrl && !alt => {
                    self.hover_scroll = self.hover_scroll.saturating_sub(5);
                    return;
                }
                _ => {
                    self.hover = None;
                    self.hover_scroll = 0;
                }
            }
        }

        self.workspace.active_mut().follow_cursor = true;
        self.completion_pending_since = None;

        if self.completion.is_some() {
            match key.code {
                KeyCode::Esc => {
                    self.completion = None;
                    self.invalidate_lsp_requests();
                    return;
                }
                KeyCode::Up => {
                    if let Some(p) = self.completion.as_mut() {
                        p.move_up();
                    }
                    return;
                }
                KeyCode::Down => {
                    if let Some(p) = self.completion.as_mut() {
                        p.move_down();
                    }
                    return;
                }
                KeyCode::Enter | KeyCode::Tab => {
                    self.accept_completion();
                    return;
                }
                KeyCode::Backspace if !ctrl && !alt => {
                    self.edit_active(|e| e.backspace());
                    self.update_completion_filter();
                    return;
                }
                KeyCode::Char(c) if !ctrl && !alt && (c.is_alphanumeric() || c == '_') => {
                    self.edit_active(|e| e.type_char(c));
                    self.update_completion_filter();
                    return;
                }
                _ => {
                    self.completion = None;
                }
            }
        }

        match key.code {
            KeyCode::Esc => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().selection_anchor = None;
            }
            KeyCode::F(12) => self.trigger_definition(),
            KeyCode::F(3) => self.trigger_hover(),
            KeyCode::Char('k') | KeyCode::Char('K') if ctrl && !shift => self.trigger_hover(),
            KeyCode::Char(' ') if ctrl => self.trigger_completion(true),
            KeyCode::Null => self.trigger_completion(true),

            KeyCode::Char('a') | KeyCode::Char('A') if ctrl && !shift => {
                self.workspace.active_mut().select_all();
            }
            KeyCode::Char('c') | KeyCode::Char('C') if ctrl => {
                if let Some(text) = self.workspace.active().copy() {
                    self.set_clipboard(text);
                    self.status_message = Some("Copied to clipboard".to_string());
                }
            }
            KeyCode::Char('x') | KeyCode::Char('X') if ctrl && !shift => {
                let mut cut_text = None;
                self.edit_active(|e| {
                    cut_text = e.cut();
                });
                if let Some(text) = cut_text {
                    self.set_clipboard(text);
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') if ctrl => {
                let text = self.get_clipboard();
                self.edit_active(|e| e.paste(&text));
            }
            KeyCode::Char('z') | KeyCode::Char('Z') if ctrl && shift => {
                self.edit_active(|e| {
                    e.redo();
                });
            }
            KeyCode::Char('z') | KeyCode::Char('Z') if ctrl && !shift => {
                self.edit_active(|e| {
                    e.undo();
                });
            }
            KeyCode::Char('y') | KeyCode::Char('Y') if ctrl && !shift => {
                self.edit_active(|e| {
                    e.redo();
                });
            }
            KeyCode::F(2) => self.open_rename_symbol(),
            KeyCode::Char('/') | KeyCode::Char('_') if ctrl => {
                self.edit_active(|e| e.toggle_comment());
            }
            KeyCode::Up if alt && !shift => self.edit_active(|e| e.move_lines_up()),
            KeyCode::Down if alt && !shift => self.edit_active(|e| e.move_lines_down()),
            KeyCode::Down if alt && shift => self.edit_active(|e| e.duplicate_lines_down()),
            KeyCode::Backspace if ctrl && shift => self.edit_active(|e| e.delete_line()),
            KeyCode::Char('k') | KeyCode::Char('K') if ctrl && shift => {
                self.edit_active(|e| e.delete_line());
            }
            KeyCode::Backspace if ctrl || alt => self.edit_active(|e| e.delete_word_backward()),
            KeyCode::Backspace => self.edit_active(|e| e.backspace()),
            KeyCode::Delete if ctrl || alt => self.edit_active(|e| e.delete_word_forward()),
            KeyCode::Delete => self.edit_active(|e| e.delete_forward()),
            KeyCode::Left if ctrl && !alt => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_word_left(shift);
            }
            KeyCode::Right if ctrl && !alt => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_word_right(shift);
            }
            KeyCode::Home if ctrl => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_doc_start(shift);
            }
            KeyCode::End if ctrl => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_doc_end(shift);
            }
            KeyCode::Up if !ctrl && !alt => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_up(shift);
            }
            KeyCode::Down if !ctrl && !alt => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_down(shift);
            }
            KeyCode::Left if !ctrl && !alt => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_left(shift);
            }
            KeyCode::Right if !ctrl && !alt => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_right(shift);
            }
            KeyCode::Home => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_home(shift);
            }
            KeyCode::End => {
                self.invalidate_lsp_requests();
                self.workspace.active_mut().move_end(shift);
            }
            KeyCode::PageUp if !ctrl => {
                self.invalidate_lsp_requests();
                self.workspace
                    .active_mut()
                    .page_up(self.last_view_height, shift);
            }
            KeyCode::PageDown if !ctrl => {
                self.invalidate_lsp_requests();
                self.workspace
                    .active_mut()
                    .page_down(self.last_view_height, shift);
            }
            KeyCode::Enter => self.edit_active(|e| e.insert_newline()),
            KeyCode::BackTab => self.edit_active(|e| e.outdent_selection()),
            KeyCode::Tab if shift => self.edit_active(|e| e.outdent_selection()),
            KeyCode::Tab => self.edit_active(|e| e.indent_selection()),
            KeyCode::Char(c) if !ctrl && !alt => {
                self.edit_active(|e| e.type_char(c));
                if c == '.' || (c == ':' && self.is_double_colon_before_cursor()) {
                    self.completion_pending_since = None;
                    self.trigger_completion(false);
                } else if c.is_alphabetic() || c == '_' {
                    self.completion_pending_since = Some(Instant::now());
                } else {
                    self.completion_pending_since = None;
                }
            }
            _ => {}
        }
    }
}
