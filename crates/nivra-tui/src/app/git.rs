use super::{apply_text_input_key, App, Focus, SidebarTab, TextInputAction};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    pub(super) fn open_git_tab(&mut self) {
        self.sidebar_visible = true;
        self.sidebar_tab = SidebarTab::Git;
        self.set_focus(Focus::Sidebar);
        self.refresh_git();
    }

    pub fn refresh_git(&mut self) {
        self.git.refresh();
        if self.git.entries.is_empty() {
            self.git_selected = 0;
            self.git_scroll_y = 0;
        } else if self.git_selected >= self.git.entries.len() {
            self.git_selected = self.git.entries.len() - 1;
        }
    }

    pub(super) fn handle_git_key(&mut self, key: KeyEvent) {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        if self.git_editing_commit {
            match key.code {
                KeyCode::Esc => {
                    self.git_editing_commit = false;
                }
                KeyCode::Enter if shift || alt => {
                    self.git_commit_input.insert_newline();
                }
                KeyCode::Up => {
                    self.git_commit_input.move_up();
                }
                KeyCode::Down => {
                    self.git_commit_input.move_down();
                }
                KeyCode::Enter => {
                    let msg = self.git_commit_input.as_str().to_string();
                    match self.git.commit(&msg) {
                        Ok(ok) => {
                            self.git_commit_input.clear();
                            self.git_editing_commit = false;
                            self.refresh_git();
                            self.status_message = Some(ok);
                        }
                        Err(err) => {
                            self.status_message = Some(err);
                        }
                    }
                }
                _ => match apply_text_input_key(&mut self.git_commit_input, key) {
                    TextInputAction::RequestCopy(text) => self.set_clipboard(text),
                    TextInputAction::RequestCut(text) => self.set_clipboard(text),
                    TextInputAction::RequestPaste => {
                        let clip = self.get_clipboard();
                        self.git_commit_input.insert_str(&clip);
                    }
                    TextInputAction::Changed | TextInputAction::Moved | TextInputAction::Ignored => {}
                },
            }
            return;
        }

        // Guard single-character shortcuts against Ctrl/Alt modifiers so Ctrl+U/Ctrl+A etc. don't trigger restore/stage
        match key.code {
            KeyCode::Up => {
                self.git_follow_selected = true;
                self.git_selected = self.git_selected.saturating_sub(1);
            }
            KeyCode::Down => {
                self.git_follow_selected = true;
                if self.git_selected + 1 < self.git.entries.len() {
                    self.git_selected += 1;
                }
            }
            KeyCode::Char(' ') | KeyCode::Char('s') if key.modifiers.is_empty() => {
                if let Some(entry) = self.git.entries.get(self.git_selected).cloned() {
                    match self.git.toggle_stage(&entry) {
                        Ok(msg) => self.status_message = Some(msg),
                        Err(err) => self.status_message = Some(err),
                    }
                    self.refresh_git();
                }
            }
            KeyCode::Char('a') if key.modifiers.is_empty() => match self.git.stage_all() {
                Ok(msg) => {
                    self.refresh_git();
                    self.status_message = Some(msg);
                }
                Err(err) => self.status_message = Some(err),
            },
            KeyCode::Char('u') if key.modifiers.is_empty() => {
                if let Some(entry) = self.git.entries.get(self.git_selected).cloned() {
                    match self.git.restore_file(&entry) {
                        Ok(msg) => {
                            let full = self.git.full_path(&entry.path);
                            if let Ok(reloaded) = self.workspace.reload_file(&full) {
                                if reloaded {
                                    self.on_active_tab_changed();
                                } else if full.exists() {
                                    self.open_file_in_workspace(full);
                                }
                            }
                            self.set_focus(Focus::Sidebar);
                            self.refresh_git();
                            self.status_message = Some(msg);
                        }
                        Err(err) => self.status_message = Some(err),
                    }
                }
            }
            KeyCode::Char('c') if key.modifiers.is_empty() => {
                self.git_editing_commit = true;
            }
            KeyCode::Char('r') if key.modifiers.is_empty() => {
                self.refresh_git();
                self.status_message = Some("Git status refreshed".to_string());
            }
            KeyCode::Enter => {
                if let Some(entry) = self.git.entries.get(self.git_selected) {
                    let full = self.git.full_path(&entry.path);
                    if full.exists() {
                        self.open_file_in_workspace(full);
                    }
                }
            }
            KeyCode::Esc => self.set_focus(Focus::Editor),
            _ => {}
        }
    }
}
