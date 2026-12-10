use super::{App, Focus, InputModal, ModalKind};
use crate::commands::CommandId;
use crate::theme;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nivra_lsp::LspLanguage;

impl App {
    pub(super) fn open_goto_line(&mut self) {
        self.focus = Focus::Editor;
        self.modal = Some(InputModal {
            kind: ModalKind::GoToLine,
            input: String::new(),
            error: None,
        });
    }

    pub(super) fn open_rename_symbol(&mut self) {
        if let Some(word) = self.workspace.active().word_under_cursor() {
            self.focus = Focus::Editor;
            self.modal = Some(InputModal {
                kind: ModalKind::RenameSymbol {
                    old_word: word.clone(),
                },
                input: word,
                error: None,
            });
        } else {
            self.status_message = Some("Place cursor on a symbol to rename".to_string());
        }
    }

    pub(super) fn handle_palette_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::F(1) => self.palette = None,
            KeyCode::Up => {
                if let Some(p) = self.palette.as_mut() {
                    p.move_up();
                }
            }
            KeyCode::Down => {
                if let Some(p) = self.palette.as_mut() {
                    p.move_down();
                }
            }
            KeyCode::Backspace => {
                if let Some(p) = self.palette.as_mut() {
                    p.pop_char();
                }
            }
            KeyCode::Enter => {
                let cmd = self.palette.as_ref().and_then(|p| p.selected_command());
                self.palette = None;
                if let Some(id) = cmd {
                    self.execute_command(id);
                }
            }
            KeyCode::Char(c) if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT => {
                if let Some(p) = self.palette.as_mut() {
                    p.push_char(c);
                }
            }
            _ => {}
        }
    }

    fn execute_command(&mut self, cmd: CommandId) {
        match cmd {
            CommandId::SaveFile => {
                if self.workspace.active_mut().save().is_ok() {
                    self.status_message = Some("Saved".to_string());
                    let editor = self.workspace.active();
                    if let Some(ref path) = editor.file_path {
                        self.lsp.save_document(path, &editor.buffer.to_string());
                    }
                    self.refresh_git();
                }
            }
            CommandId::SaveAll => {
                if self.workspace.save_all().is_ok() {
                    self.status_message = Some("Saved all files".to_string());
                    for buf in &self.workspace.buffers {
                        if let Some(ref path) = buf.file_path {
                            self.lsp.save_document(path, &buf.buffer.to_string());
                        }
                    }
                    self.refresh_git();
                }
            }
            CommandId::SwitchTheme => {
                let t = theme::cycle();
                self.workspace.set_syntax_theme(t.syntax_theme);
                self.status_message = Some(format!("Theme: {}", t.name));
            }
            CommandId::ToggleHiddenFiles => {
                let _ = self.explorer.toggle_hidden();
                let state = if self.explorer.show_hidden {
                    "shown"
                } else {
                    "hidden"
                };
                self.status_message = Some(format!("Hidden files: {}", state));
            }
            CommandId::RefreshExplorer => {
                let _ = self.explorer.rebuild();
                self.status_message = Some("Explorer refreshed".to_string());
            }
            CommandId::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
                if !self.sidebar_visible {
                    self.focus = Focus::Editor;
                }
            }
            CommandId::FindInFiles => self.open_project_search(),
            CommandId::GoToLine => self.open_goto_line(),
            CommandId::RenameSymbol => self.open_rename_symbol(),
            CommandId::ToggleComment => self.edit_active(|e| e.toggle_comment()),
            CommandId::NewTab => {
                self.flush_lsp_changes();
                self.workspace.new_tab();
                self.focus = Focus::Editor;
                self.on_active_tab_changed();
            }
            CommandId::CloseTab => {
                self.flush_lsp_changes();
                self.workspace.close_active_tab();
                self.on_active_tab_changed();
            }
            CommandId::InstallRustAnalyzer => {
                self.status_message = Some("Starting rust-analyzer setup...".to_string());
                self.installer.install(LspLanguage::Rust);
            }
            CommandId::InstallPyright => {
                self.status_message = Some("Starting pyright setup...".to_string());
                self.installer.install(LspLanguage::Python);
            }
            CommandId::NewFile => self.open_new_file_prompt(),
            CommandId::NewFolder => self.open_new_folder_prompt(),
            CommandId::RenameFile => self.open_rename_file_prompt(),
            CommandId::DeleteFile => self.open_delete_file_prompt(),
            CommandId::ToggleTerminal => self.toggle_terminal(),
            CommandId::OpenGit => self.open_git_tab(),
        }
    }

    pub(super) fn handle_modal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.modal = None,
            KeyCode::Backspace => {
                if let Some(m) = self.modal.as_mut() {
                    m.input.pop();
                    m.error = None;
                }
            }
            KeyCode::Enter => {
                let Some(modal) = self.modal.as_ref() else {
                    return;
                };
                let kind = modal.kind.clone();
                let input = modal.input.trim().to_string();

                match kind {
                    ModalKind::GoToLine => match input.parse::<usize>() {
                        Ok(line) if line >= 1 => {
                            self.workspace.active_mut().goto_line(line);
                            self.modal = None;
                        }
                        _ => {
                            if let Some(m) = self.modal.as_mut() {
                                m.error = Some("Enter a valid line number".to_string());
                            }
                        }
                    },
                    ModalKind::RenameSymbol { old_word } => {
                        if input.is_empty()
                            || !input.chars().all(|c| c.is_alphanumeric() || c == '_')
                        {
                            if let Some(m) = self.modal.as_mut() {
                                m.error = Some("Invalid identifier".to_string());
                            }
                            return;
                        }
                        let mut replaced = 0;
                        self.edit_active(|e| {
                            replaced = e.rename_word(&old_word, &input);
                        });
                        self.modal = None;
                        self.status_message = Some(format!(
                            "Renamed '{}' -> '{}' ({} occurrences)",
                            old_word, input, replaced
                        ));
                    }
                }
            }
            KeyCode::Char(c) if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT => {
                if let Some(m) = self.modal.as_mut() {
                    m.input.push(c);
                    m.error = None;
                }
            }
            _ => {}
        }
    }
}
