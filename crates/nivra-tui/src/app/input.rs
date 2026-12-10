use super::{App, Focus, SearchField, SidebarTab};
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
                KeyCode::Up if alt => {
                    self.resize_terminal_by(2);
                    return;
                }
                KeyCode::Down if alt => {
                    self.resize_terminal_by(-2);
                    return;
                }
                _ => {
                    if let Some(term) = self.terminal.as_mut() {
                        if term.is_exited() {
                            self.terminal_visible = false;
                            self.focus = Focus::Editor;
                        } else {
                            term.handle_key(key);
                        }
                    }
                    return;
                }
            }
        }

        match key.code {
            KeyCode::Char('q') if ctrl && !shift => {
                self.should_quit = true;
                return;
            }
            KeyCode::Char('s') if ctrl && !shift => {
                if self.workspace.active_mut().save().is_ok() {
                    let editor = self.workspace.active();
                    if let Some(ref path) = editor.file_path {
                        self.lsp.save_document(path, &editor.buffer.to_string());
                        self.refresh_git();
                    }
                }
                return;
            }
            KeyCode::Char('f') | KeyCode::Char('F') if ctrl && shift => {
                self.open_project_search();
                return;
            }
            KeyCode::Char('f') if ctrl && !shift => {
                self.open_search(false);
                return;
            }
            KeyCode::Char('h') if ctrl && !shift => {
                self.open_search(true);
                return;
            }
            KeyCode::Char('p') if ctrl && !shift => {
                self.finder = Some(QuickFinder::new(&self.explorer.root));
                return;
            }
            KeyCode::Char('n') if ctrl && !shift => {
                self.flush_lsp_changes();
                self.workspace.new_tab();
                self.focus = Focus::Editor;
                self.on_active_tab_changed();
                return;
            }
            KeyCode::Char('w') if ctrl && !shift => {
                self.flush_lsp_changes();
                self.workspace.close_active_tab();
                self.on_active_tab_changed();
                return;
            }
            KeyCode::Right if alt => {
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
            KeyCode::Left if alt => {
                if self.hover.is_some() {
                    self.hover = None;
                    return;
                }
                if !self.jump_back_definition() {
                    self.flush_lsp_changes();
                    self.workspace.prev_tab();
                    self.on_active_tab_changed();
                }
                return;
            }
            KeyCode::PageUp if ctrl => {
                self.flush_lsp_changes();
                self.workspace.prev_tab();
                self.on_active_tab_changed();
                return;
            }
            KeyCode::Char('b') if ctrl && !shift => {
                self.sidebar_visible = !self.sidebar_visible;
                if !self.sidebar_visible {
                    self.focus = Focus::Editor;
                }
                return;
            }
            KeyCode::Char('e') | KeyCode::Char('E') if ctrl => {
                if !self.sidebar_visible || self.sidebar_tab != SidebarTab::Explorer {
                    self.sidebar_visible = true;
                    self.sidebar_tab = SidebarTab::Explorer;
                    self.focus = Focus::Sidebar;
                } else {
                    self.focus = match self.focus {
                        Focus::Sidebar => Focus::Editor,
                        Focus::Editor | Focus::Terminal => Focus::Sidebar,
                    };
                }
                return;
            }
            KeyCode::F(1) => {
                self.palette = Some(CommandPalette::new());
                return;
            }
            KeyCode::Char('g') if ctrl && !shift => {
                self.open_goto_line();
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
            for c in text.chars().filter(|c| *c != '\n' && *c != '\r') {
                palette.push_char(c);
            }
            return;
        }
        if let Some(modal) = self.modal.as_mut() {
            for c in text.chars().filter(|c| *c != '\n' && *c != '\r') {
                modal.input.push(c);
            }
            modal.error = None;
            return;
        }
        if let Some(finder) = self.finder.as_mut() {
            for c in text.chars().filter(|c| *c != '\n' && *c != '\r') {
                finder.push_char(c);
            }
            return;
        }
        if let Some(prompt) = self.prompt.as_mut() {
            for c in text.chars().filter(|c| *c != '\n' && *c != '\r') {
                prompt.input.push(c);
            }
            prompt.error = None;
            return;
        }
        if self.search.is_some() {
            let clean: String = text.chars().filter(|c| *c != '\n' && *c != '\r').collect();
            let mut updated_find = false;
            if let Some(bar) = self.search.as_mut() {
                match bar.active_field {
                    SearchField::Find => {
                        bar.state.query.push_str(&clean);
                        updated_find = true;
                    }
                    SearchField::Replace => bar.state.replace.push_str(&clean),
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
                    let clean: String = text.chars().filter(|c| *c != '\n' && *c != '\r').collect();
                    self.project_search.query.push_str(&clean);
                    self.project_search.search(&self.explorer.root);
                }
                SidebarTab::Git if self.git_editing_commit => {
                    let clean: String = text.chars().filter(|c| *c != '\n' && *c != '\r').collect();
                    self.git_commit_input.push_str(&clean);
                }
                _ => {}
            }
            return;
        }
        if self.focus == Focus::Terminal {
            if let Some(term) = self.terminal.as_mut() {
                term.write_bytes(text.as_bytes());
            }
            return;
        }
        self.edit_active(|e| e.paste(text));
    }

    fn handle_editor_key(&mut self, key: KeyEvent) {
        self.workspace.active_mut().follow_cursor = true;
        self.completion_pending_since = None;
        self.hover = None;

        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        if self.completion.is_some() {
            match key.code {
                KeyCode::Esc => {
                    self.completion = None;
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
            KeyCode::F(12) => self.trigger_definition(),
            KeyCode::F(3) => self.trigger_hover(),
            KeyCode::Char('k') | KeyCode::Char('K') if ctrl && !shift => self.trigger_hover(),
            KeyCode::Char(' ') if ctrl => self.trigger_completion(),
            KeyCode::Null => self.trigger_completion(),

            KeyCode::Char('a') if ctrl && !shift => {
                self.workspace.active_mut().select_all();
            }
            KeyCode::Char('c') | KeyCode::Char('C') if ctrl => {
                if let Some(text) = self.workspace.active().copy() {
                    self.set_clipboard(text);
                    self.status_message = Some("Copied to clipboard".to_string());
                }
            }
            KeyCode::Char('x') if ctrl && !shift => {
                let mut cut_text = None;
                self.edit_active(|e| {
                    cut_text = e.cut();
                });
                if let Some(text) = cut_text {
                    self.set_clipboard(text);
                }
            }
            KeyCode::Char('v') if ctrl && !shift => {
                let text = self.get_clipboard();
                self.edit_active(|e| e.paste(&text));
            }
            KeyCode::Char('z') if ctrl && !shift => self.edit_active(|e| {
                e.undo();
            }),
            KeyCode::Char('y') if ctrl && !shift => self.edit_active(|e| {
                e.redo();
            }),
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
            KeyCode::Up if !ctrl && !alt => self.workspace.active_mut().move_up(shift),
            KeyCode::Down if !ctrl && !alt => self.workspace.active_mut().move_down(shift),
            KeyCode::Left if !ctrl && !alt => self.workspace.active_mut().move_left(shift),
            KeyCode::Right if !ctrl && !alt => self.workspace.active_mut().move_right(shift),
            KeyCode::Home => self.workspace.active_mut().move_home(shift),
            KeyCode::End => self.workspace.active_mut().move_end(shift),
            KeyCode::PageUp if !ctrl => {
                self.workspace
                    .active_mut()
                    .page_up(self.last_view_height, shift);
            }
            KeyCode::PageDown if !ctrl => {
                self.workspace
                    .active_mut()
                    .page_down(self.last_view_height, shift);
            }
            KeyCode::Enter => self.edit_active(|e| e.insert_newline()),
            KeyCode::Tab => self.edit_active(|e| e.insert_str("    ")),
            KeyCode::Char(c) if !ctrl && !alt => {
                self.edit_active(|e| e.type_char(c));
                if c == '.' || (c == ':' && self.is_double_colon_before_cursor()) {
                    self.completion_pending_since = None;
                    self.trigger_completion();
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
