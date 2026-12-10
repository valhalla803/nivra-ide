pub mod client;
pub mod installer;
pub mod manager;
pub mod protocol;
pub mod registry;
pub mod types;

pub use installer::{InstallEvent, LspInstaller};
pub use manager::LspManager;
pub use registry::{
    all_servers, binary_source_label, custom_config_path, ensure_custom_config_file,
    find_server_binary, find_spec_by_id, find_spec_for_path, is_locally_installed, lsp_root_dir,
    mason_bin_dir, reload_registry, InstallStrategy, LspServerSpec,
};
pub use types::{
    CompletionItem, CompletionKind, Diagnostic, DiagnosticSeverity, HoverInfo, LocationTarget,
    LspEvent,
};
