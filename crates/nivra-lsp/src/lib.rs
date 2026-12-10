pub mod client;
pub mod installer;
pub mod manager;
pub mod protocol;
pub mod registry;
pub mod types;

pub use installer::{InstallEvent, LspInstaller};
pub use manager::LspManager;
pub use registry::{find_server_binary, lsp_root_dir, LspLanguage};
pub use types::{
    CompletionItem, CompletionKind, Diagnostic, DiagnosticSeverity, HoverInfo, LocationTarget,
    LspEvent,
};
