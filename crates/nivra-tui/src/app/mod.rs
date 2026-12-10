mod clipboard;
mod commands;
mod completion;
mod explorer;
mod input;
mod lsp;
mod mouse;
mod search;
mod git;

pub use completion::CompletionPopup;
use crate::commands::CommandPalette;
use crate::layout::UiLayout;
use crate::terminal::EmbeddedTerminal;
use nivra_core::git::GitState;

use arboard::Clipboard;

use nivra_core::{Editor, FileExplorer, ProjectSearch, QuickFinder, SearchState, Workspace};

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
    pub input: String,
    pub error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SearchField {
    Find,
    Replace,
}

pub struct SearchBar {
    pub state: SearchState,
    pub show_replace: bool,
    pub active_field: SearchField,
}

#[derive(Clone, PartialEq, Eq)]
pub enum ModalKind {
    GoToLine,
    RenameSymbol { old_word: String },
}

pub struct InputModal {
    pub kind: ModalKind,
    pub input: String,
    pub error: Option<String>,
}

pub struct App {
    pub workspace: Workspace,
    pub explorer: FileExplorer,
    pub focus: Focus,
    pub sidebar_tab: SidebarTab,
    pub sidebar_visible: bool,
    pub project_search: ProjectSearch,
    pub prompt: Option<ExplorerPrompt>,
    pub finder: Option<QuickFinder>,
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
    pub terminal: Option<EmbeddedTerminal>,
    pub terminal_visible: bool,
    pub terminal_height: u16,
    pub resizing_terminal: bool,
    pub git: GitState,
    pub git_selected: usize,
    pub git_scroll_y: usize,
    pub git_commit_input: String,
    pub git_editing_commit: bool,
    clipboard: Option<Clipboard>,
    fallback_clipboard: String,
    dragging_editor: bool,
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
            prompt: None,
            finder: None,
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
            terminal: None,
            terminal_visible: false,
            terminal_height: 12,
            resizing_terminal: false,
            git,
            git_selected: 0,
            git_scroll_y: 0,
            git_commit_input: String::new(),
            git_editing_commit: false,
            clipboard: Clipboard::new().ok(),
            fallback_clipboard: String::new(),
            dragging_editor: false,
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

    fn edit_active<F>(&mut self, edit: F)
    where
        F: FnOnce(&mut Editor),
    {
        self.workspace.edit_active(edit);
        self.mark_lsp_dirty();
    }

    pub(super) fn on_active_tab_changed(&mut self) {
        self.hover = None;
        self.completion = None;
        self.completion_pending_since = None;
        self.refresh_search();
        self.check_lsp_for_active_file();
        self.sync_active_to_lsp();
    }

    pub fn open_file_in_workspace(&mut self, path: PathBuf) {
        self.flush_lsp_changes();
        if self.workspace.open_file(path).is_ok() {
            self.focus = Focus::Editor;
            self.on_active_tab_changed();
        }
    }

    pub fn toggle_terminal(&mut self) {
        if self.terminal_visible {
            self.terminal_visible = false;
            if self.focus == Focus::Terminal {
                self.focus = Focus::Editor;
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
        self.focus = Focus::Terminal;
    }

    pub fn resize_terminal_by(&mut self, delta: i16) {
        let next = (self.terminal_height as i16 + delta).clamp(4, 40) as u16;
        self.terminal_height = next;
    }
}
