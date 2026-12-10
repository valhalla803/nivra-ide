mod clipboard;
mod commands;
mod completion;
mod explorer;
mod git;
mod input;
mod lsp;
mod mouse;
mod search;

pub use completion::CompletionPopup;
use crate::commands::CommandPalette;
use crate::layout::UiLayout;
use crate::terminal::EmbeddedTerminal;
use crate::text_input::TextInput;
use arboard::Clipboard;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nivra_core::git::GitState;
use nivra_core::{Editor, FileExplorer, ProjectSearch, QuickFinder, SearchState, Workspace};
use nivra_lsp::protocol::normalize_abs_path;
use nivra_lsp::{Diagnostic, HoverInfo, LocationTarget, LspInstaller, LspLanguage, LspManager};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    Editor,
    Terminal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Explorer,
    Search,
    Git,
}

#[derive(Clone, PartialEq, Eq)]
pub enum PromptKind {
    NewFile,
    NewFolder,
    Rename,
    DeleteConfirm { name: String, is_dir: bool },
}

pub struct ExplorerPrompt {
    pub kind: PromptKind,
    pub input: TextInput,
    pub error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SearchField {
    Find,
    Replace,
}

pub struct SearchBar {
    pub state: SearchState,
    pub find_input: TextInput,
    pub replace_input: TextInput,
    pub show_replace: bool,
    pub active_field: SearchField,
}

#[derive(Clone, PartialEq, Eq)]
pub enum ModalKind {
    GoToLine,
    RenameSymbol { old_word: String },
    SaveAs,
    ConfirmQuit,
    ConfirmCloseTab { idx: usize },
}

pub struct InputModal {
    pub kind: ModalKind,
    pub input: TextInput,
    pub error: Option<String>,
}

pub(super) enum TextInputAction {
    Ignored,
    Moved,
    Changed,
    RequestCopy(String),
    RequestCut(String),
    RequestPaste,
}

pub(super) fn apply_text_input_key(input: &mut TextInput, key: KeyEvent) -> TextInputAction {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);

    match key.code {
        KeyCode::Char('c') | KeyCode::Char('C') if ctrl => {
            TextInputAction::RequestCopy(input.text.clone())
        }
        KeyCode::Char('x') | KeyCode::Char('X') if ctrl => {
            let text = input.text.clone();
            input.clear();
            TextInputAction::RequestCut(text)
        }
        KeyCode::Char('v') | KeyCode::Char('V') if ctrl => TextInputAction::RequestPaste,
        KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
            if !input.is_empty() {
                input.clear();
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Char('w') | KeyCode::Char('W') if ctrl => {
            if input.delete_word_backward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Char('a') | KeyCode::Char('A') if ctrl => {
            input.move_home();
            TextInputAction::Moved
        }
        KeyCode::Char('e') | KeyCode::Char('E') if ctrl => {
            input.move_end();
            TextInputAction::Moved
        }
        KeyCode::Backspace if ctrl || alt => {
            if input.delete_word_backward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Delete if ctrl || alt => {
            if input.delete_word_forward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Backspace => {
            if input.backspace() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Delete => {
            if input.delete_forward() {
                TextInputAction::Changed
            } else {
                TextInputAction::Moved
            }
        }
        KeyCode::Left if ctrl || alt => {
            input.move_word_left();
            TextInputAction::Moved
        }
        KeyCode::Right if ctrl || alt => {
            input.move_word_right();
            TextInputAction::Moved
        }
        KeyCode::Left => {
            input.move_left();
            TextInputAction::Moved
        }
        KeyCode::Right => {
            input.move_right();
            TextInputAction::Moved
        }
        KeyCode::Home => {
            input.move_home();
            TextInputAction::Moved
        }
        KeyCode::End => {
            input.move_end();
            TextInputAction::Moved
        }
        KeyCode::Char(c) if !ctrl && !alt => {
            input.insert_char(c);
            TextInputAction::Changed
        }
        _ => TextInputAction::Ignored,
    }
}

pub struct App {
    pub workspace: Workspace,
    pub explorer: FileExplorer,
    pub focus: Focus,
    pub sidebar_tab: SidebarTab,
    pub sidebar_visible: bool,
    pub project_search: ProjectSearch,
    pub project_search_input: TextInput,
    pub prompt: Option<ExplorerPrompt>,
    pub finder: Option<QuickFinder>,
    pub finder_input: TextInput,
    pub search: Option<SearchBar>,
    pub palette: Option<CommandPalette>,
    pub modal: Option<InputModal>,
    pub layout: UiLayout,
    pub status_message: Option<String>,
    pub diagnostics: HashMap<PathBuf, Vec<Diagnostic>>,
    pub last_view_height: usize,
    pub should_quit: bool,
    pub completion: Option<CompletionPopup>,
    pub hover: Option<HoverInfo>,
    pub hover_scroll: usize,
    pub terminal: Option<EmbeddedTerminal>,
    pub terminal_visible: bool,
    pub terminal_height: u16,
    pub resizing_terminal: bool,
    pub git: GitState,
    pub git_selected: usize,
    pub git_scroll_y: usize,
    pub git_follow_selected: bool,
    pub git_commit_input: TextInput,
    pub git_editing_commit: bool,
    pub tab_scroll_x: usize,
    pub outline_visible: bool,
    clipboard: Option<Clipboard>,
    fallback_clipboard: String,
    dragging_editor: bool,
    dragging_scrollbar: bool,
    last_click_time: Option<Instant>,
    last_click_pos: (u16, u16),
    click_streak: u8,
    last_git_click_time: Option<Instant>,
    last_git_click_idx: Option<usize>,
    installer: LspInstaller,
    noticed_missing_lsp: HashSet<LspLanguage>,
    lsp: LspManager,
    lsp_dirty_since: Option<Instant>,
    lsp_dirty_path: Option<PathBuf>,
    pushed_diagnostics: HashMap<PathBuf, Vec<Diagnostic>>,
    pulled_diagnostics: HashMap<PathBuf, Vec<Diagnostic>>,
    completion_seq: u64,
    completion_pending_since: Option<Instant>,
    nav_history: Vec<LocationTarget>,
    lsp_req_seq: u64,
}

impl App {
    pub fn new(file_path: Option<PathBuf>, root_dir: PathBuf) -> io::Result<Self> {
        let workspace = Workspace::new(file_path)?;
        let explorer = FileExplorer::new(root_dir)?;
        let git = GitState::new(explorer.root.clone());
        let lsp = LspManager::new(explorer.root.clone());

        let mut app = Self {
            workspace,
            explorer,
            focus: Focus::Editor,
            sidebar_tab: SidebarTab::Explorer,
            sidebar_visible: true,
            project_search: ProjectSearch::new(),
            project_search_input: TextInput::new(),
            prompt: None,
            finder: None,
            finder_input: TextInput::new(),
            search: None,
            palette: None,
            modal: None,
            layout: UiLayout::default(),
            status_message: None,
            diagnostics: HashMap::new(),
            last_view_height: 20,
            should_quit: false,
            completion: None,
            hover: None,
            hover_scroll: 0,
            terminal: None,
            terminal_visible: false,
            terminal_height: 12,
            resizing_terminal: false,
            git,
            git_selected: 0,
            git_scroll_y: 0,
            git_follow_selected: true,
            git_commit_input: TextInput::multiline(),
            git_editing_commit: false,
            tab_scroll_x: 0,
            outline_visible: false,
            clipboard: Clipboard::new().ok(),
            fallback_clipboard: String::new(),
            dragging_editor: false,
            dragging_scrollbar: false,
            last_click_time: None,
            last_click_pos: (0, 0),
            click_streak: 0,
            last_git_click_time: None,
            last_git_click_idx: None,
            installer: LspInstaller::new(),
            noticed_missing_lsp: HashSet::new(),
            lsp,
            lsp_dirty_since: None,
            lsp_dirty_path: None,
            pushed_diagnostics: HashMap::new(),
            pulled_diagnostics: HashMap::new(),
            completion_seq: 0,
            completion_pending_since: None,
            nav_history: Vec::new(),
            lsp_req_seq: 0,
        };

        app.check_lsp_for_active_file();
        app.sync_active_to_lsp();
        Ok(app)
    }

    pub fn has_overlay(&self) -> bool {
        self.palette.is_some()
            || self.modal.is_some()
            || self.finder.is_some()
            || self.prompt.is_some()
    }

    pub(super) fn invalidate_lsp_requests(&mut self) {
        self.lsp_req_seq = self.lsp_req_seq.wrapping_add(1);
        self.completion_seq = self.completion_seq.wrapping_add(1);
        self.completion_pending_since = None;
    }

    pub(super) fn set_focus(&mut self, focus: Focus) {
        if self.focus != focus {
            self.focus = focus;
            self.hover = None;
            self.hover_scroll = 0;
            self.completion = None;
            self.invalidate_lsp_requests();
        }
        if focus != Focus::Sidebar || self.sidebar_tab != SidebarTab::Git {
            self.git_editing_commit = false;
        }
    }

    fn edit_active<F>(&mut self, edit: F)
    where
        F: FnOnce(&mut Editor),
    {
        self.workspace.edit_active(edit);
        self.mark_lsp_dirty();
    }

    pub(super) fn on_active_tab_changed(&mut self) {
        self.hover = None;
        self.hover_scroll = 0;
        self.completion = None;
        self.invalidate_lsp_requests();
        self.refresh_search();
        self.check_lsp_for_active_file();
        self.sync_active_to_lsp();
    }

    pub fn open_file_in_workspace(&mut self, path: PathBuf) {
        self.flush_lsp_changes();
        if self.workspace.open_file(path).is_ok() {
            self.set_focus(Focus::Editor);
            self.on_active_tab_changed();
        }
    }

    pub(super) fn save_active_file(&mut self) {
        self.flush_lsp_changes();
        if self.workspace.active().file_path.is_none() {
            self.open_save_as();
            return;
        }
        match self.workspace.active_mut().save() {
            Ok(()) => {
                self.status_message = Some("Saved".to_string());
                let editor = self.workspace.active();
                if let Some(ref path) = editor.file_path {
                    self.lsp.save_document(path, &editor.buffer.to_string());
                }
                self.refresh_git();
            }
            Err(err) => {
                self.status_message = Some(format!("Save failed: {}", err));
            }
        }
    }

    pub(super) fn request_close_tab(&mut self, idx: usize) {
        if self.workspace.tab_is_dirty(idx) {
            self.modal = Some(InputModal {
                kind: ModalKind::ConfirmCloseTab { idx },
                input: TextInput::new(),
                error: None,
            });
        } else {
            self.force_close_tab(idx);
        }
    }

    pub(super) fn force_close_tab(&mut self, idx: usize) {
        self.flush_lsp_changes();
        let closed_path = self
            .workspace
            .buffers
            .get(idx)
            .and_then(|b| b.file_path.clone());
        self.workspace.close_tab(idx);
        if let Some(path) = closed_path {
            let norm = normalize_abs_path(&path);
            let still_open = self.workspace.buffers.iter().any(|b| {
                b.file_path
                    .as_ref()
                    .is_some_and(|p| normalize_abs_path(p) == norm)
            });
            if !still_open {
                self.lsp.close_document(&path);
            }
        }
        self.on_active_tab_changed();
    }

    pub(super) fn request_quit(&mut self) {
        if self.workspace.has_unsaved_changes() {
            self.modal = Some(InputModal {
                kind: ModalKind::ConfirmQuit,
                input: TextInput::new(),
                error: None,
            });
        } else {
            self.should_quit = true;
        }
    }

    pub fn toggle_terminal(&mut self) {
        if self.terminal_visible {
            self.terminal_visible = false;
            if self.focus == Focus::Terminal {
                self.set_focus(Focus::Editor);
            }
            return;
        }

        let needs_spawn = self
            .terminal
            .as_ref()
            .is_none_or(EmbeddedTerminal::is_exited);
        if needs_spawn {
            match EmbeddedTerminal::spawn(&self.explorer.root, self.terminal_height, 80) {
                Ok(term) => self.terminal = Some(term),
                Err(err) => {
                    self.status_message = Some(err);
                    return;
                }
            }
        }
        self.terminal_visible = true;
        self.set_focus(Focus::Terminal);
    }

    pub(super) fn restart_terminal(&mut self) {
        match EmbeddedTerminal::spawn(&self.explorer.root, self.terminal_height, 80) {
            Ok(term) => {
                self.terminal = Some(term);
                self.terminal_visible = true;
                self.set_focus(Focus::Terminal);
            }
            Err(err) => {
                self.status_message = Some(err);
            }
        }
    }

    pub fn resize_terminal_by(&mut self, delta: i16) {
        let next = (self.terminal_height as i16 + delta).clamp(4, 40) as u16;
        self.terminal_height = next;
    }
}
