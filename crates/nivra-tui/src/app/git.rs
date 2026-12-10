use super::{App, Focus, SidebarTab};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    pub(super) fn open_git_tab(&mut self) {
        self.sidebar_visible = true;
        self.sidebar_tab = SidebarTab::Git;
        self.focus = Focus::Sidebar;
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
        if self.git_editing_commit {
            match key.code {
                KeyCode::Esc => {
                    self.git_editing_commit = false;
                }
                KeyCode::Backspace => {
                    self.git_commit_input.pop();
                }
                KeyCode::Enter => {
                    let msg = self.git_commit_input.clone();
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
                KeyCode::Char(c)
                    if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT =>
                {
                    self.git_commit_input.push(c);
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Up => {
                self.git_selected = self.git_selected.saturating_sub(1);
            }
            KeyCode::Down => {
                if self.git_selected + 1 < self.git.entries.len() {
                    self.git_selected += 1;
                }
            }
            KeyCode::Char(' ') | KeyCode::Char('s') => {
                if let Some(entry) = self.git.entries.get(self.git_selected).cloned() {
                    match self.git.toggle_stage(&entry) {
                        Ok(msg) => self.status_message = Some(msg),
                        Err(err) => self.status_message = Some(err),
                    }
                    self.refresh_git();
                }
            }
            KeyCode::Char('a') => match self.git.stage_all() {
                Ok(msg) => {
                    self.refresh_git();
                    self.status_message = Some(msg);
                }
                Err(err) => self.status_message = Some(err),
            },
            KeyCode::Char('u') => {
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
                            self.focus = Focus::Sidebar;
                            self.refresh_git();
                            self.status_message = Some(msg);
                        }
                        Err(err) => self.status_message = Some(err),
                    }
                }
            }
            KeyCode::Char('c') => {
                self.git_editing_commit = true;
            }
            KeyCode::Char('r') => {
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
            KeyCode::Esc => self.focus = Focus::Editor,
            _ => {}
        }
    }
}
