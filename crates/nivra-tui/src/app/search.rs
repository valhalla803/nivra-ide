use super::{App, Focus, SearchBar, SearchField, SidebarTab};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nivra_core::SearchState;

impl App {
    pub(super) fn open_search(&mut self, show_replace: bool) {
        let initial_query = self
            .workspace
            .active()
            .selected_text()
            .filter(|s| !s.contains('\n'))
            .unwrap_or_default();

        let active_field = if show_replace && !initial_query.is_empty() {
            SearchField::Replace
        } else {
            SearchField::Find
        };

        self.focus = Focus::Editor;
        self.search = Some(SearchBar {
            state: SearchState::new(initial_query),
            show_replace,
            active_field,
        });
        self.refresh_search();
    }

    pub(super) fn refresh_search(&mut self) {
        let cursor = {
            let editor = self.workspace.active();
            (editor.cursor_row, editor.cursor_col)
        };

        let target = if let Some(bar) = self.search.as_mut() {
            bar.state.update(&self.workspace.active().buffer, cursor);
            bar.state.current_match().map(|m| (m.row, m.start_col))
        } else {
            None
        };

        if let Some((row, col)) = target {
            self.workspace.active_mut().jump_to(row, col);
        }
    }

    pub(super) fn handle_search_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);

        match key.code {
            KeyCode::Esc => {
                self.search = None;
            }
            KeyCode::Char('f') if ctrl => {
                if let Some(bar) = self.search.as_mut() {
                    bar.active_field = SearchField::Find;
                }
            }
            KeyCode::Char('h') if ctrl => {
                if let Some(bar) = self.search.as_mut() {
                    bar.show_replace = true;
                    bar.active_field = SearchField::Replace;
                }
            }
            KeyCode::Tab => {
                if let Some(bar) = self.search.as_mut() {
                    if !bar.show_replace {
                        bar.show_replace = true;
                        bar.active_field = SearchField::Replace;
                    } else {
                        bar.active_field = match bar.active_field {
                            SearchField::Find => SearchField::Replace,
                            SearchField::Replace => SearchField::Find,
                        };
                    }
                }
            }
            KeyCode::Char('c') | KeyCode::Char('C') if alt => {
                if let Some(bar) = self.search.as_mut() {
                    bar.state.case_sensitive = !bar.state.case_sensitive;
                }
                self.refresh_search();
            }
            KeyCode::Char('a') | KeyCode::Char('A') if alt => {
                let (matches, replacement) = match self.search.as_ref() {
                    Some(bar) => (bar.state.matches.clone(), bar.state.replace.clone()),
                    None => return,
                };
                if !matches.is_empty() {
                    self.edit_active(|e| e.replace_all(&matches, &replacement));
                    self.refresh_search();
                }
            }
            KeyCode::Up => {
                let target = self
                    .search
                    .as_mut()
                    .and_then(|b| b.state.prev_match().map(|m| (m.row, m.start_col)));
                if let Some((row, col)) = target {
                    self.workspace.active_mut().jump_to(row, col);
                }
            }
            KeyCode::Down => {
                let target = self
                    .search
                    .as_mut()
                    .and_then(|b| b.state.next_match().map(|m| (m.row, m.start_col)));
                if let Some((row, col)) = target {
                    self.workspace.active_mut().jump_to(row, col);
                }
            }
            KeyCode::Enter if shift => {
                let target = self
                    .search
                    .as_mut()
                    .and_then(|b| b.state.prev_match().map(|m| (m.row, m.start_col)));
                if let Some((row, col)) = target {
                    self.workspace.active_mut().jump_to(row, col);
                }
            }
            KeyCode::Enter => {
                let field = self.search.as_ref().map(|b| b.active_field);
                match field {
                    Some(SearchField::Find) => {
                        let target = self
                            .search
                            .as_mut()
                            .and_then(|b| b.state.next_match().map(|m| (m.row, m.start_col)));
                        if let Some((row, col)) = target {
                            self.workspace.active_mut().jump_to(row, col);
                        }
                    }
                    Some(SearchField::Replace) => {
                        let action = self.search.as_ref().and_then(|b| {
                            b.state
                                .current_match()
                                .map(|m| (m.start_char, m.end_char, b.state.replace.clone()))
                        });
                        if let Some((start, end, replacement)) = action {
                            self.edit_active(|e| e.replace_range(start, end, &replacement));
                            self.refresh_search();
                        }
                    }
                    None => {}
                }
            }
            KeyCode::Backspace => {
                let mut updated_find = false;
                if let Some(bar) = self.search.as_mut() {
                    match bar.active_field {
                        SearchField::Find => {
                            bar.state.query.pop();
                            updated_find = true;
                        }
                        SearchField::Replace => {
                            bar.state.replace.pop();
                        }
                    }
                }
                if updated_find {
                    self.refresh_search();
                }
            }
            KeyCode::Char(c) if !ctrl && !alt => {
                let mut updated_find = false;
                if let Some(bar) = self.search.as_mut() {
                    match bar.active_field {
                        SearchField::Find => {
                            bar.state.query.push(c);
                            updated_find = true;
                        }
                        SearchField::Replace => {
                            bar.state.replace.push(c);
                        }
                    }
                }
                if updated_find {
                    self.refresh_search();
                }
            }
            _ => {}
        }
    }

    pub(super) fn open_project_search(&mut self) {
        let selected = self
            .workspace
            .active()
            .selected_text()
            .filter(|s| !s.contains('\n'));

        self.sidebar_visible = true;
        self.sidebar_tab = SidebarTab::Search;
        self.focus = Focus::Sidebar;

        if let Some(text) = selected {
            self.project_search.query = text;
            self.project_search.search(&self.explorer.root);
        }
    }

    pub(super) fn handle_project_search_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Esc => {
                self.focus = Focus::Editor;
            }
            KeyCode::Up => self.project_search.move_up(),
            KeyCode::Down => self.project_search.move_down(),
            KeyCode::Char('c') | KeyCode::Char('C') if alt => {
                self.project_search.case_sensitive = !self.project_search.case_sensitive;
                self.project_search.search(&self.explorer.root);
            }
            KeyCode::Backspace => {
                self.project_search.query.pop();
                self.project_search.search(&self.explorer.root);
            }
            KeyCode::Enter => {
                let target = self
                    .project_search
                    .selected_match()
                    .map(|m| (m.path.clone(), m.row, m.col));
                if let Some((path, row, col)) = target {
                    self.open_file_in_workspace(path);
                    self.workspace.active_mut().jump_to(row, col);
                }
            }
            KeyCode::Char(c) if !ctrl && !alt => {
                self.project_search.query.push(c);
                self.project_search.search(&self.explorer.root);
            }
            _ => {}
        }
    }
}
