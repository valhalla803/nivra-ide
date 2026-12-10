use super::{apply_text_input_key, App, Focus, InputModal, ModalKind, TextInputAction};
use crate::commands::CommandId;
use crate::text_input::TextInput;
use crate::theme;
use crossterm::event::{KeyCode, KeyEvent};
use nivra_lsp::LspLanguage;
use std::path::PathBuf;

impl App {
    pub(super) fn open_goto_line(&mut self) {
        self.set_focus(Focus::Editor);
        self.modal = Some(InputModal {
            kind: ModalKind::GoToLine,
            input: TextInput::new(),
            error: None,
        });
    }

    pub(super) fn open_save_as(&mut self) {
        self.set_focus(Focus::Editor);
        let initial = self
            .workspace
            .active()
            .file_path
            .as_ref()
            .and_then(|p| p.strip_prefix(&self.explorer.root).ok().or(Some(p.as_path())))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.modal = Some(InputModal {
            kind: ModalKind::SaveAs,
            input: TextInput::with_text(initial),
            error: None,
        });
    }

    pub(super) fn open_rename_symbol(&mut self) {
        if let Some(word) = self.workspace.active().word_under_cursor() {
            self.set_focus(Focus::Editor);
            self.modal = Some(InputModal {
                kind: ModalKind::RenameSymbol {
                    old_word: word.clone(),
                },
                input: TextInput::with_text(word),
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
            KeyCode::Enter => {
                let cmd = self.palette.as_ref().and_then(|p| p.selected_command());
                self.palette = None;
                if let Some(id) = cmd {
                    self.execute_command(id);
                }
            }
            _ => {
                let action = if let Some(p) = self.palette.as_mut() {
                    apply_text_input_key(&mut p.query, key)
                } else {
                    TextInputAction::Ignored
                };
                match action {
                    TextInputAction::Changed => {
                        if let Some(p) = self.palette.as_mut() {
                            p.update_filter();
                        }
                    }
                    TextInputAction::RequestCopy(text) => self.set_clipboard(text),
                    TextInputAction::RequestCut(text) => {
                        self.set_clipboard(text);
                        if let Some(p) = self.palette.as_mut() {
                            p.update_filter();
                        }
                    }
                    TextInputAction::RequestPaste => {
                        let clip = self.get_clipboard();
                        if let Some(p) = self.palette.as_mut() {
                            p.insert_str(&clip);
                        }
                    }
                    TextInputAction::Moved | TextInputAction::Ignored => {}
                }
            }
        }
    }

    pub(super) fn execute_command(&mut self, cmd: CommandId) {
        match cmd {
            CommandId::SaveFile => self.save_active_file(),
            CommandId::SaveAs => self.open_save_as(),
            CommandId::SaveAll => {
                self.flush_lsp_changes();
                let (saved, untitled, errors) = self.workspace.save_all_detailed();
                for buf in &self.workspace.buffers {
                    if let Some(ref path) = buf.file_path {
                        self.lsp.save_document(path, &buf.buffer.to_string());
                    }
                }
                self.refresh_git();
                if !errors.is_empty() {
                    self.status_message = Some(format!(
                        "Saved {} files ({} failed: {})",
                        saved,
                        errors.len(),
                        errors[0]
                    ));
                } else if untitled > 0 {
                    self.status_message = Some(format!(
                        "Saved {} files ({} untitled skipped — use Ctrl+Shift+S)",
                        saved, untitled
                    ));
                } else {
                    self.status_message = Some(format!("Saved all files ({})", saved));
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
            CommandId::ToggleOutline => {
                self.outline_visible = !self.outline_visible;
                self.status_message = Some(if self.outline_visible {
                    "Code Outline shown (Alt+O)".to_string()
                } else {
                    "Code Outline hidden".to_string()
                });
            }
            CommandId::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
                if !self.sidebar_visible && self.focus == Focus::Sidebar {
                    self.set_focus(Focus::Editor);
                }
            }
            CommandId::FindInFiles => self.open_project_search(),
            CommandId::GoToLine => self.open_goto_line(),
            CommandId::JumpBack => {
                if !self.jump_back_definition() {
                    self.status_message = Some("No previous navigation location".to_string());
                }
            }
            CommandId::NextDiagnostic => self.next_diagnostic(),
            CommandId::PrevDiagnostic => self.prev_diagnostic(),
            CommandId::RenameSymbol => self.open_rename_symbol(),
            CommandId::ToggleComment => self.edit_active(|e| e.toggle_comment()),
            CommandId::NewTab => {
                self.flush_lsp_changes();
                self.workspace.new_tab();
                self.set_focus(Focus::Editor);
                self.on_active_tab_changed();
            }
            CommandId::CloseTab => {
                let idx = self.workspace.active;
                self.request_close_tab(idx);
            }
            CommandId::InstallRustAnalyzer => {
                if self.installer.install(LspLanguage::Rust) {
                    self.status_message = Some("Starting rust-analyzer setup...".to_string());
                } else {
                    self.status_message =
                        Some("rust-analyzer installation already in progress".to_string());
                }
            }
            CommandId::InstallPyright => {
                if self.installer.install(LspLanguage::Python) {
                    self.status_message = Some("Starting pyright setup...".to_string());
                } else {
                    self.status_message =
                        Some("pyright installation already in progress".to_string());
                }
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
        let kind = match self.modal.as_ref() {
            Some(m) => m.kind.clone(),
            None => return,
        };

        // Confirmation modals (ConfirmQuit, ConfirmCloseTab)
        match kind {
            ModalKind::ConfirmQuit => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.modal = None;
                        self.should_quit = true;
                    }
                    KeyCode::Char('s') | KeyCode::Char('S') => {
                        let (_, untitled, errors) = self.workspace.save_all_detailed();
                        self.modal = None;
                        if errors.is_empty() && untitled == 0 {
                            self.should_quit = true;
                        } else {
                            self.status_message = Some(
                                "Some files could not be saved (untitled or error)".to_string(),
                            );
                        }
                    }
                    KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                        self.modal = None;
                    }
                    _ => {}
                }
                return;
            }
            ModalKind::ConfirmCloseTab { idx } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.modal = None;
                        self.force_close_tab(idx);
                    }
                    KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                        self.modal = None;
                    }
                    _ => {}
                }
                return;
            }
            _ => {}
        }

        match key.code {
            KeyCode::Esc => self.modal = None,
            KeyCode::Enter => {
                let Some(modal) = self.modal.as_ref() else {
                    return;
                };
                let input = modal.input.as_str().trim().to_string();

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
                    ModalKind::SaveAs => {
                        if input.is_empty() {
                            if let Some(m) = self.modal.as_mut() {
                                m.error = Some("Enter a file path".to_string());
                            }
                            return;
                        }
                        let raw = PathBuf::from(&input);
                        let target = if raw.is_absolute() {
                            raw
                        } else {
                            self.explorer.root.join(raw)
                        };
                        match self.workspace.save_active_as(target) {
                            Ok(()) => {
                                self.modal = None;
                                let _ = self.explorer.rebuild();
                                self.refresh_git();
                                self.check_lsp_for_active_file();
                                self.sync_active_to_lsp();
                                self.status_message = Some("Saved".to_string());
                            }
                            Err(err) => {
                                if let Some(m) = self.modal.as_mut() {
                                    m.error = Some(err.to_string());
                                }
                            }
                        }
                    }
                    ModalKind::ConfirmQuit | ModalKind::ConfirmCloseTab { .. } => {}
                }
            }
            _ => {
                let action = if let Some(m) = self.modal.as_mut() {
                    apply_text_input_key(&mut m.input, key)
                } else {
                    TextInputAction::Ignored
                };
                match action {
                    TextInputAction::Changed => {
                        if let Some(m) = self.modal.as_mut() {
                            m.error = None;
                        }
                    }
                    TextInputAction::RequestCopy(text) => self.set_clipboard(text),
                    TextInputAction::RequestCut(text) => {
                        self.set_clipboard(text);
                        if let Some(m) = self.modal.as_mut() {
                            m.error = None;
                        }
                    }
                    TextInputAction::RequestPaste => {
                        let clip = self.get_clipboard();
                        if let Some(m) = self.modal.as_mut() {
                            m.input.insert_str(&clip);
                            m.error = None;
                        }
                    }
                    TextInputAction::Moved | TextInputAction::Ignored => {}
                }
            }
        }
    }
}
