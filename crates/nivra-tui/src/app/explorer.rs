use super::{apply_text_input_key, App, ExplorerPrompt, Focus, PromptKind, SidebarTab, TextInputAction};
use crate::text_input::TextInput;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    pub(super) fn open_new_file_prompt(&mut self) {
        self.sidebar_visible = true;
        self.sidebar_tab = SidebarTab::Explorer;
        self.start_prompt(PromptKind::NewFile, String::new());
    }

    pub(super) fn open_new_folder_prompt(&mut self) {
        self.sidebar_visible = true;
        self.sidebar_tab = SidebarTab::Explorer;
        self.start_prompt(PromptKind::NewFolder, String::new());
    }

    pub(super) fn open_rename_file_prompt(&mut self) {
        if let Some(node) = self.explorer.selected_node() {
            let current_name = node.name.clone();
            self.sidebar_visible = true;
            self.sidebar_tab = SidebarTab::Explorer;
            self.start_prompt(PromptKind::Rename, current_name);
        } else {
            self.status_message = Some("No file selected in Explorer".to_string());
        }
    }

    pub(super) fn open_delete_file_prompt(&mut self) {
        if let Some(node) = self.explorer.selected_node() {
            let name = node.name.clone();
            let is_dir = node.is_dir;
            self.sidebar_visible = true;
            self.sidebar_tab = SidebarTab::Explorer;
            self.start_prompt(PromptKind::DeleteConfirm { name, is_dir }, String::new());
        } else {
            self.status_message = Some("No file selected in Explorer".to_string());
        }
    }

    pub(super) fn handle_finder_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {
                self.finder = None;
            }
            KeyCode::Char('p') | KeyCode::Char('P') if ctrl => {
                self.finder = None;
            }
            KeyCode::Up => {
                if let Some(f) = self.finder.as_mut() {
                    f.move_up();
                }
            }
            KeyCode::Down => {
                if let Some(f) = self.finder.as_mut() {
                    f.move_down();
                }
            }
            KeyCode::Enter => {
                let selected = self.finder.as_ref().and_then(|f| f.selected_path());
                self.finder = None;
                if let Some(path) = selected {
                    self.open_file_in_workspace(path);
                }
            }
            _ => match apply_text_input_key(&mut self.finder_input, key) {
                TextInputAction::Changed => {
                    if let Some(f) = self.finder.as_mut() {
                        f.set_query(self.finder_input.text.clone());
                    }
                }
                TextInputAction::RequestCopy(text) => self.set_clipboard(text),
                TextInputAction::RequestCut(text) => {
                    self.set_clipboard(text);
                    if let Some(f) = self.finder.as_mut() {
                        f.set_query(self.finder_input.text.clone());
                    }
                }
                TextInputAction::RequestPaste => {
                    let clip = self.get_clipboard();
                    self.finder_input.insert_str(&clip);
                    if let Some(f) = self.finder.as_mut() {
                        f.set_query(self.finder_input.text.clone());
                    }
                }
                TextInputAction::Moved | TextInputAction::Ignored => {}
            },
        }
    }

    fn start_prompt(&mut self, kind: PromptKind, initial_input: String) {
        self.prompt = Some(ExplorerPrompt {
            kind,
            input: TextInput::with_text(initial_input),
            error: None,
        });
    }

    pub(super) fn handle_prompt_key(&mut self, key: KeyEvent) {
        let is_delete_confirm = matches!(
            self.prompt.as_ref().map(|p| &p.kind),
            Some(PromptKind::DeleteConfirm { .. })
        );

        if is_delete_confirm {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    match self.explorer.delete_selected() {
                        Ok(deleted_path) => {
                            self.lsp.close_document(&deleted_path);
                            self.workspace.handle_path_deleted(&deleted_path);
                            self.prompt = None;
                            self.on_active_tab_changed();
                            self.refresh_git();
                        }
                        Err(err) => {
                            if let Some(prompt) = self.prompt.as_mut() {
                                prompt.error = Some(err.to_string());
                            }
                        }
                    }
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.prompt = None;
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Esc => {
                self.prompt = None;
            }
            KeyCode::Enter => {
                let Some(prompt) = self.prompt.as_ref() else {
                    return;
                };
                let kind = prompt.kind.clone();
                let name = prompt.input.as_str().to_string();

                match kind {
                    PromptKind::NewFile => match self.explorer.create_file(&name) {
                        Ok(created_file) => {
                            self.prompt = None;
                            self.open_file_in_workspace(created_file);
                            self.refresh_git();
                        }
                        Err(err) => {
                            if let Some(p) = self.prompt.as_mut() {
                                p.error = Some(err.to_string());
                            }
                        }
                    },
                    PromptKind::NewFolder => match self.explorer.create_folder(&name) {
                        Ok(_) => {
                            self.prompt = None;
                            self.refresh_git();
                        }
                        Err(err) => {
                            if let Some(p) = self.prompt.as_mut() {
                                p.error = Some(err.to_string());
                            }
                        }
                    },
                    PromptKind::Rename => match self.explorer.rename_selected(&name) {
                        Ok((old_path, new_path)) => {
                            self.lsp.close_document(&old_path);
                            self.workspace.handle_path_renamed(&old_path, &new_path);
                            self.prompt = None;
                            self.on_active_tab_changed();
                            self.refresh_git();
                        }
                        Err(err) => {
                            if let Some(p) = self.prompt.as_mut() {
                                p.error = Some(err.to_string());
                            }
                        }
                    },
                    PromptKind::DeleteConfirm { .. } => {}
                }
            }
            _ => {
                let action = if let Some(prompt) = self.prompt.as_mut() {
                    apply_text_input_key(&mut prompt.input, key)
                } else {
                    TextInputAction::Ignored
                };
                match action {
                    TextInputAction::Changed => {
                        if let Some(prompt) = self.prompt.as_mut() {
                            prompt.error = None;
                        }
                    }
                    TextInputAction::RequestCopy(text) => self.set_clipboard(text),
                    TextInputAction::RequestCut(text) => {
                        self.set_clipboard(text);
                        if let Some(prompt) = self.prompt.as_mut() {
                            prompt.error = None;
                        }
                    }
                    TextInputAction::RequestPaste => {
                        let clip = self.get_clipboard();
                        if let Some(prompt) = self.prompt.as_mut() {
                            prompt.input.insert_str(&clip);
                            prompt.error = None;
                        }
                    }
                    TextInputAction::Moved | TextInputAction::Ignored => {}
                }
            }
        }
    }

    pub(super) fn handle_explorer_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up => {
                self.explorer.follow_selected = true;
                self.explorer.move_up();
            }
            KeyCode::Down => {
                self.explorer.follow_selected = true;
                self.explorer.move_down();
            }
            KeyCode::Right => {
                self.explorer.follow_selected = true;
                let _ = self.explorer.expand_selected();
            }
            KeyCode::Left => {
                self.explorer.follow_selected = true;
                let _ = self.explorer.collapse_or_parent();
            }
            KeyCode::Char('n') if key.modifiers.is_empty() => self.open_new_file_prompt(),
            KeyCode::Char('N') if key.modifiers == KeyModifiers::SHIFT => {
                self.open_new_folder_prompt()
            }
            KeyCode::F(2) => self.open_rename_file_prompt(),
            KeyCode::Delete => self.open_delete_file_prompt(),
            KeyCode::Enter => {
                if let Ok(Some(file_path)) = self.explorer.toggle_or_open() {
                    self.open_file_in_workspace(file_path);
                }
            }
            KeyCode::Esc => self.set_focus(Focus::Editor),
            _ => {}
        }
    }
}
