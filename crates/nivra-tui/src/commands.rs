use crate::text_input::TextInput;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandId {
    SaveFile,
    SaveAs,
    SaveAll,
    SwitchTheme,
    ToggleHiddenFiles,
    RefreshExplorer,
    ToggleSidebar,
    ToggleOutline,
    FindInFiles,
    GoToLine,
    RenameSymbol,
    ToggleComment,
    NextDiagnostic,
    PrevDiagnostic,
    JumpBack,
    NewTab,
    CloseTab,
    OpenLspManager,
    EditLspConfig,
    InstallRustAnalyzer,
    InstallPyright,
    NewFile,
    NewFolder,
    RenameFile,
    DeleteFile,
    ToggleTerminal,
    OpenGit,
}

pub struct CommandSpec {
    pub id: CommandId,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec { id: CommandId::SaveAll, label: "File: Save All", shortcut: "" },
    CommandSpec { id: CommandId::SaveFile, label: "File: Save", shortcut: "Ctrl+S" },
    CommandSpec { id: CommandId::SaveAs, label: "File: Save As...", shortcut: "Ctrl+Shift+S" },
    CommandSpec { id: CommandId::SwitchTheme, label: "Preferences: Switch Color Theme", shortcut: "" },
    CommandSpec { id: CommandId::ToggleHiddenFiles, label: "Explorer: Toggle Hidden Files", shortcut: "" },
    CommandSpec { id: CommandId::RefreshExplorer, label: "Explorer: Refresh Tree", shortcut: "" },
    CommandSpec { id: CommandId::ToggleSidebar, label: "View: Toggle Sidebar", shortcut: "Ctrl+B" },
    CommandSpec { id: CommandId::ToggleOutline, label: "View: Toggle Code Outline", shortcut: "Alt+O" },
    CommandSpec { id: CommandId::FindInFiles, label: "Search: Find in Files", shortcut: "Ctrl+Shift+F" },
    CommandSpec { id: CommandId::GoToLine, label: "Go: Go to Line...", shortcut: "Ctrl+G" },
    CommandSpec { id: CommandId::JumpBack, label: "Go: Jump Back", shortcut: "Ctrl+O" },
    CommandSpec { id: CommandId::NextDiagnostic, label: "Problems: Next Diagnostic", shortcut: "F8" },
    CommandSpec { id: CommandId::PrevDiagnostic, label: "Problems: Previous Diagnostic", shortcut: "Shift+F8" },
    CommandSpec { id: CommandId::RenameSymbol, label: "Editor: Rename Symbol", shortcut: "F2" },
    CommandSpec { id: CommandId::ToggleComment, label: "Editor: Toggle Line Comment", shortcut: "Ctrl+/" },
    CommandSpec { id: CommandId::NewTab, label: "File: New Tab", shortcut: "Ctrl+N" },
    CommandSpec { id: CommandId::CloseTab, label: "File: Close Tab", shortcut: "Ctrl+W" },
    CommandSpec { id: CommandId::OpenLspManager, label: "LSP: Manage & Install Servers (Mason)", shortcut: "Alt+M" },
    CommandSpec { id: CommandId::EditLspConfig, label: "LSP: Edit Custom Servers (lsp.json)", shortcut: "" },
    CommandSpec { id: CommandId::InstallRustAnalyzer, label: "LSP: Install rust-analyzer", shortcut: "" },
    CommandSpec { id: CommandId::InstallPyright, label: "LSP: Install pyright", shortcut: "" },
    CommandSpec { id: CommandId::NewFile, label: "File: New File", shortcut: "Explorer: n" },
    CommandSpec { id: CommandId::NewFolder, label: "File: New Folder", shortcut: "Explorer: Shift+N" },
    CommandSpec { id: CommandId::RenameFile, label: "File: Rename Selected", shortcut: "Explorer: F2" },
    CommandSpec { id: CommandId::DeleteFile, label: "File: Delete Selected", shortcut: "Explorer: Del" },
    CommandSpec { id: CommandId::ToggleTerminal, label: "Terminal: Toggle Terminal", shortcut: "F4 / Ctrl+`" },
    CommandSpec { id: CommandId::OpenGit, label: "Git: Source Control", shortcut: "Alt+G" },
];

pub struct CommandPalette {
    pub query: TextInput,
    pub filtered: Vec<usize>,
    pub selected: usize,
    pub scroll_y: usize,
}

impl CommandPalette {
    pub fn new() -> Self {
        let mut palette = Self {
            query: TextInput::new(),
            filtered: Vec::new(),
            selected: 0,
            scroll_y: 0,
        };
        palette.update_filter();
        palette
    }

    pub fn adjust_scroll(&mut self, view_height: usize) {
        if view_height == 0 {
            return;
        }
        if self.selected < self.scroll_y {
            self.scroll_y = self.selected;
        } else if self.selected >= self.scroll_y + view_height {
            self.scroll_y = self.selected + 1 - view_height;
        }
    }

    pub fn insert_str(&mut self, s: &str) {
        self.query.insert_str(s);
        self.update_filter();
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.filtered.len() {
            self.selected += 1;
        }
    }

    pub fn selected_command(&self) -> Option<CommandId> {
        let idx = *self.filtered.get(self.selected)?;
        Some(COMMANDS[idx].id)
    }

    pub fn update_filter(&mut self) {
        let q = self.query.as_str().to_lowercase();
        self.filtered = COMMANDS
            .iter()
            .enumerate()
            .filter(|(_, cmd)| q.is_empty() || cmd.label.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        self.selected = 0;
        self.scroll_y = 0;
    }
}
