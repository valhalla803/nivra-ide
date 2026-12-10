use super::{App, Focus, PromptKind, SearchField, SidebarTab};
use crate::commands::CommandPalette;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nivra_core::QuickFinder;
use std::time::Instant;

impl App {
    pub fn handle_key(&mut self, key: KeyEvent) {
        self.status_message = None;

        if self.palette.is_some() {
            self.handle_palette_key(key);
            return;
        }
        if self.modal.is_some() {
            self.handle_modal_key(key);
            return;
        }
        if self.finder.is_some() {
            self.handle_finder_key(key);
            return;
        }
        if self.prompt.is_some() {
            self.handle_prompt_key(key);
            return;
        }
        if self.search.is_some() {
            self.handle_search_key(key);
            return;
        }

        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        if self.focus == Focus::Terminal {
            match key.code {
                KeyCode::F(4) => {
                    self.toggle_terminal();
                    return;
                }
                KeyCode::Char('`') if ctrl => {
                    self.toggle_terminal();
                    return;
                }
                KeyCode::F(1) => {
                    self.palette = Some(CommandPalette::new());
                    return;
                }
                KeyCode::Char('p') | KeyCode::Char('P') if ctrl && shift => {
                    self.palette = Some(CommandPalette::new());
                    return;
                }
                KeyCode::Char('v') | KeyCode::Char('V') if ctrl => {
                    let text = self.get_clipboard();
                    if let Some(term) = self.terminal.as_mut() {
                        if !term.is_exited() {
                            term.paste_text(&text);
                        }
                    }
                    return;
                }
                KeyCode::Up if alt => {
                    self.resize_terminal_by(2);
                    return;
                }
                KeyCode::Down if alt => {
                    self.resize_terminal_by(-2);
                    return;
                }
                _ => {
                    let exited = self.terminal.as_ref().is_none_or(|t| t.is_exited());
                    if exited {
                        if key.code == KeyCode::Enter {
                            self.restart_terminal();
                        } else if key.code == KeyCode::Esc {
                            self.terminal_visible = false;
                            self.set_focus(Focus::Editor);
                        }
                    } else if let Some(term) = self.terminal.as_mut() {
                        term.handle_key(key);
                    }
                    return;
                }
            }
        }

        // Global shortcuts
        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') if ctrl && !shift => {
                self.git_editing_commit = false;
                self.request_quit();
                return;
            }
            KeyCode::Char('s') | KeyCode::Char('S') if ctrl && shift => {
                self.git_editing_commit = false;
                self.open_save_as();
                return;
            }
            KeyCode::Char('s') | KeyCode::Char('S') if ctrl && !shift => {
                self.save_active_file();
                return;
            }
            KeyCode::Char('f') | KeyCode::Char('F') if ctrl && shift => {
                self.git_editing_commit = false;
                self.open_project_search();
                return;
            }
            KeyCode::Char('f') | KeyCode::Char('F') if ctrl && !shift => {
                self.git_editing_commit = false;
                self.open_search(false);
                return;
            }
            KeyCode::Char('h') | KeyCode::Char('H') if ctrl && !shift => {
                self.git_editing_commit = false;
                self.open_search(true);
                return;
            }
            KeyCode::Char('p') | KeyCode::Char('P') if ctrl && shift => {
                self.git_editing_commit = false;
                self.palette = Some(CommandPalette::new());
                return;
            }
            KeyCode::Char('p') | KeyCode::Char('P') if ctrl && !shift => {
                self.git_editing_commit = false;
                self.finder = Some(QuickFinder::new(&self.explorer.root));
                self.finder_input.clear();
                return;
            }
            KeyCode::Char('n') | KeyCode::Char('N') if ctrl && !shift => {
                self.git_editing_commit = false;
                self.flush_lsp_changes();
                self.workspace.new_tab();
                self.set_focus(Focus::Editor);
                self.on_active_tab_changed();
                return;
            }
            KeyCode::Char('w') | KeyCode::Char('W') if ctrl && !shift && !self.git_editing_commit => {
                let idx = self.workspace.active;
                self.request_close_tab(idx);
                return;
            }
            KeyCode::Right if alt && !ctrl && !self.git_editing_commit => {
                self.flush_lsp_changes();
                self.workspace.next_tab();
                self.on_active_tab_changed();
                return;
            }
            KeyCode::PageDown if ctrl => {
                self.flush_lsp_changes();
                self.workspace.next_tab();
                self.on_active_tab_changed();
                return;
            }
            KeyCode::Left if alt && !ctrl && !self.git_editing_commit => {
                self.flush_lsp_changes();
                self.workspace.prev_tab();
                self.on_active_tab_changed();
                return;
            }
            KeyCode::PageUp if ctrl => {
                self.flush_lsp_changes();
                self.workspace.prev_tab();
                self.on_active_tab_changed();
                return;
            }
            KeyCode::Char('o') | KeyCode::Char('O') if ctrl && !shift => {
                if !self.jump_back_definition() {
                    self.status_message = Some("No previous navigation location".to_string());
                }
                return;
            }
            KeyCode::F(8) if shift => {
                self.prev_diagnostic();
                return;
            }
            KeyCode::F(8) => {
                self.next_diagnostic();
                return;
            }
            KeyCode::Char('b') | KeyCode::Char('B') if ctrl && !shift => {
                self.sidebar_visible = !self.sidebar_visible;
                if !self.sidebar_visible && self.focus == Focus::Sidebar {
                    self.set_focus(Focus::Editor);
                }
                return;
            }
            KeyCode::Char('e') | KeyCode::Char('E') if ctrl && !self.git_editing_commit => {
                if !self.sidebar_visible || self.sidebar_tab != SidebarTab::Explorer {
                    self.sidebar_visible = true;
                    self.sidebar_tab = SidebarTab::Explorer;
                    self.set_focus(Focus::Sidebar);
                } else {
                    let next = match self.focus {
                        Focus::Sidebar => Focus::Editor,
                        Focus::Editor | Focus::Terminal => Focus::Sidebar,
                    };
                    self.set_focus(next);
                }
                return;
            }
            KeyCode::F(1) => {
                self.git_editing_commit = false;
                self.palette = Some(CommandPalette::new());
                return;
            }
            KeyCode::Char('g') | KeyCode::Char('G') if ctrl && !shift => {
                self.git_editing_commit = false;
                self.open_goto_line();
                return;
            }
            KeyCode::Char('o') | KeyCode::Char('O') if alt && !ctrl => {
                self.outline_visible = !self.outline_visible;
                return;
            }
            KeyCode::Char('g') | KeyCode::Char('G') if alt => {
                self.open_git_tab();
                return;
            }
            KeyCode::F(4) => {
                self.toggle_terminal();
                return;
            }
            KeyCode::Char('`') if ctrl => {
                self.toggle_terminal();
                return;
            }
            _ => {}
        }

        match self.focus {
            Focus::Sidebar => match self.sidebar_tab {
                SidebarTab::Explorer => self.handle_explorer_key(key),
                SidebarTab::Search => self.handle_project_search_key(key),
                SidebarTab::Git => self.handle_git_key(key),
            },
            Focus::Editor => self.handle_editor_key(key),
            Focus::Terminal => {}
        }
    }

    pub fn handle_paste(&mut self, text: &str) {
        if let Some(palette) = self.palette.as_mut() {
            palette.insert_str(text);
            return;
        }
        if let Some(modal) = self.modal.as_mut() {
            if matches!(
                modal.kind,
                super::ModalKind::ConfirmQuit | super::ModalKind::ConfirmCloseTab { .. }
            ) {
                return;
            }
            modal.input.insert_str(text);
            modal.error = None;
            return;
        }
        if self.finder.is_some() {
            self.finder_input.insert_str(text);
            if let Some(finder) = self.finder.as_mut() {
                finder.set_query(self.finder_input.text.clone());
            }
            return;
        }
        if let Some(prompt) = self.prompt.as_mut() {
            if matches!(prompt.kind, PromptKind::DeleteConfirm { .. }) {
                return;
            }
            prompt.input.insert_str(text);
            prompt.error = None;
            return;
        }
        if self.search.is_some() {
            let mut updated_find = false;
            if let Some(bar) = self.search.as_mut() {
                match bar.active_field {
                    SearchField::Find => {
                        bar.find_input.insert_str(text);
                        bar.state.query = bar.find_input.text.clone();
                        updated_find = true;
                    }
                    SearchField::Replace => {
                        bar.replace_input.insert_str(text);
                        bar.state.replace = bar.replace_input.text.clone();
                    }
                }
            }
            if updated_find {
                self.refresh_search();
            }
            return;
        }
        if self.focus == Focus::Sidebar {
            match self.sidebar_tab {
                SidebarTab::Search => {
                    self.project_search_input.insert_str(text);
                    self.project_search.query = self.project_search_input.text.clone();
                    self.project_search.search(&self.explorer.root);
                }
                SidebarTab::Git if self.git_editing_commit => {
                    // Multiline paste preserved in git commit message!
                    self.git_commit_input.insert_str(text);
                }
                _ => {}
            }
            return;
        }
        if self.focus == Focus::Terminal {
            if let Some(term) = self.terminal.as_mut() {
                if !term.is_exited() {
                    term.paste_text(text);
                }
            }
            return;
        }
        self.edit_active(|e| e.paste(text));
    }

    fn handle_editor_key(&mut self, key: KeyEvent) {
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
