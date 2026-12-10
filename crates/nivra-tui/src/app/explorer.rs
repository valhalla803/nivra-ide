use super::{App, ExplorerPrompt, Focus, PromptKind, SidebarTab};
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
        match (key.modifiers, key.code) {
            (_, KeyCode::Esc) | (KeyModifiers::CONTROL, KeyCode::Char('p')) => {
                self.finder = None;
            }
            (_, KeyCode::Up) => {
                if let Some(f) = self.finder.as_mut() {
                    f.move_up();
                }
            }
            (_, KeyCode::Down) => {
                if let Some(f) = self.finder.as_mut() {
                    f.move_down();
                }
            }
            (_, KeyCode::Backspace) => {
                if let Some(f) = self.finder.as_mut() {
                    f.pop_char();
                }
            }
            (_, KeyCode::Enter) => {
                let selected = self.finder.as_ref().and_then(|f| f.selected_path());
                self.finder = None;
                if let Some(path) = selected {
                    self.open_file_in_workspace(path);
                }
            }
            (KeyModifiers::NONE | KeyModifiers::SHIFT, KeyCode::Char(c)) => {
                if let Some(f) = self.finder.as_mut() {
                    f.push_char(c);
                }
            }
            _ => {}
        }
    }

    fn start_prompt(&mut self, kind: PromptKind, initial_input: String) {
        self.prompt = Some(ExplorerPrompt {
            kind,
            input: initial_input,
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
                            self.workspace.handle_path_deleted(&deleted_path);
                            self.prompt = None;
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
            KeyCode::Backspace => {
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.input.pop();
                    prompt.error = None;
                }
            }
            KeyCode::Enter => {
                let Some(prompt) = self.prompt.as_ref() else {
                    return;
                };
                let kind = prompt.kind.clone();
                let name = prompt.input.clone();

                match kind {
                    PromptKind::NewFile => match self.explorer.create_file(&name) {
                        Ok(created_file) => {
                            self.prompt = None;
                            self.open_file_in_workspace(created_file);
                        }
                        Err(err) => {
                            if let Some(p) = self.prompt.as_mut() {
                                p.error = Some(err.to_string());
                            }
                        }
                    },
                    PromptKind::NewFolder => match self.explorer.create_folder(&name) {
                        Ok(_) => self.prompt = None,
                        Err(err) => {
                            if let Some(p) = self.prompt.as_mut() {
                                p.error = Some(err.to_string());
                            }
                        }
                    },
                    PromptKind::Rename => match self.explorer.rename_selected(&name) {
                        Ok((old_path, new_path)) => {
                            self.workspace.handle_path_renamed(&old_path, &new_path);
                            self.prompt = None;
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
            KeyCode::Char(c) if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT => {
                if let Some(prompt) = self.prompt.as_mut() {
                    prompt.input.push(c);
                    prompt.error = None;
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_explorer_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up => self.explorer.move_up(),
            KeyCode::Down => self.explorer.move_down(),
            KeyCode::Right => {
                let _ = self.explorer.expand_selected();
            }
            KeyCode::Left => {
                let _ = self.explorer.collapse_or_parent();
            }
            KeyCode::Char('n') => self.open_new_file_prompt(),
            KeyCode::Char('N') => self.open_new_folder_prompt(),
            KeyCode::F(2) => self.open_rename_file_prompt(),
            KeyCode::Delete => self.open_delete_file_prompt(),
            KeyCode::Enter => {
                if let Ok(Some(file_path)) = self.explorer.toggle_or_open() {
                    self.open_file_in_workspace(file_path);
                }
            }
            KeyCode::Esc => self.focus = Focus::Editor,
            _ => {}
        }
    }
}
