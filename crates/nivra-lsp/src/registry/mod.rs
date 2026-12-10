mod builtins;
mod detect;

pub use detect::{
    binary_source_label, find_in_path, find_server_binary, is_locally_installed, lsp_root_dir,
    mason_bin_dir,
};

use serde::Deserialize;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallStrategy {
    RustAnalyzer,
    Pyright,
    Npm { packages: Vec<String>, dir: String },
    GoInstall { package: String },
    CargoInstall { crate_name: String },
    Zls,
    Command { cmd: String },
    System { hint: String },
}

#[derive(Clone, Debug)]
pub struct LspServerSpec {
    pub id: String,
    pub name: String,
    pub server: String,
    pub binary: String,
    pub args: Vec<String>,
    pub extensions: Vec<String>,
    pub language_id: String,
    pub ext_language_ids: Vec<(String, String)>,
    pub install: InstallStrategy,
    pub is_custom: bool,
}

impl LspServerSpec {
    pub fn extensions_label(&self) -> String {
        self.extensions
            .iter()
            .map(|e| format!(".{}", e))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn install_method_label(&self) -> &'static str {
        match &self.install {
            InstallStrategy::RustAnalyzer => "rustup / GitHub",
            InstallStrategy::Pyright => "npm / pip",
            InstallStrategy::Npm { dir, .. } if dir == "vscode-langservers-extracted" => {
                "npm (web pack)"
            }
            InstallStrategy::Npm { .. } => "npm",
            InstallStrategy::GoInstall { .. } => "go install",
            InstallStrategy::CargoInstall { .. } => "cargo",
            InstallStrategy::Zls => "GitHub / system",
            InstallStrategy::Command { .. } => "command",
            InstallStrategy::System { .. } => "system",
        }
    }

    pub fn language_id_for_path(&self, path: &Path) -> &str {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let low = ext.to_lowercase();
            for (k, v) in &self.ext_language_ids {
                if k == &low {
                    return v.as_str();
                }
            }
        }
        self.language_id.as_str()
    }

    pub fn local_install_dir(&self) -> PathBuf {
        let folder = match &self.install {
            InstallStrategy::Npm { dir, .. } => dir.as_str(),
            _ => self.server.as_str(),
        };
        lsp_root_dir().join(folder)
    }

    pub fn matches_path(&self, path: &Path) -> bool {
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        let low = ext.to_lowercase();
        self.extensions.iter().any(|e| e == &low)
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum CustomInstall {
    Npm {
        packages: Vec<String>,
        dir: Option<String>,
    },
    Go {
        package: String,
    },
    Cargo {
        #[serde(rename = "crate")]
        crate_name: String,
    },
    Command {
        cmd: String,
    },
    System {
        hint: Option<String>,
    },
}

#[derive(Deserialize)]
struct CustomLspEntry {
    id: String,
    name: Option<String>,
    server: String,
    binary: Option<String>,
    args: Option<Vec<String>>,
    extensions: Vec<String>,
    language_id: Option<String>,
    install: Option<CustomInstall>,
}

pub fn custom_config_path() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("nivra").join("lsp.json");
    }
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".config")
            .join("nivra")
            .join("lsp.json");
    }
    if let Some(app_data) = env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(app_data).join("nivra").join("lsp.json");
    }
    PathBuf::from(".nivra").join("lsp.json")
}

const DEFAULT_CUSTOM_CONFIG: &str = r#"[
  {
    "id": "example-custom",
    "name": "Example Custom LSP",
    "server": "my-lang-server",
    "binary": "my-lang-server",
    "args": ["--stdio"],
    "extensions": ["myext"],
    "language_id": "myext",
    "install": { "kind": "system", "hint": "Install my-lang-server and put it in PATH or Mason" }
  }
]
"#;

pub fn ensure_custom_config_file() -> io::Result<PathBuf> {
    let path = custom_config_path();
    if !path.exists() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, DEFAULT_CUSTOM_CONFIG)?;
    }
    Ok(path)
}

fn load_custom_entries() -> Result<Vec<LspServerSpec>, String> {
    let path = custom_config_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let entries: Vec<CustomLspEntry> = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid {}: {}", path.display(), e))?;

    let mut out = Vec::new();
    for entry in entries {
        if entry.id == "example-custom" || entry.id.trim().is_empty() || entry.server.trim().is_empty() {
            continue;
        }
        let binary = entry.binary.unwrap_or_else(|| entry.server.clone());
        let name = entry.name.unwrap_or_else(|| entry.id.clone());
        let language_id = entry.language_id.unwrap_or_else(|| entry.id.clone());
        let extensions: Vec<String> = entry
            .extensions
            .into_iter()
            .map(|e| e.trim_start_matches('.').to_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        let install = match entry.install {
            Some(CustomInstall::Npm { packages, dir }) => InstallStrategy::Npm {
                packages,
                dir: dir.unwrap_or_else(|| entry.server.clone()),
            },
            Some(CustomInstall::Go { package }) => InstallStrategy::GoInstall { package },
            Some(CustomInstall::Cargo { crate_name }) => {
                InstallStrategy::CargoInstall { crate_name }
            }
            Some(CustomInstall::Command { cmd }) => InstallStrategy::Command { cmd },
            Some(CustomInstall::System { hint }) => InstallStrategy::System {
                hint: hint.unwrap_or_else(|| format!("Install {} into PATH or Mason", binary)),
            },
            None => InstallStrategy::System {
                hint: format!("Install {} into PATH or Mason", binary),
            },
        };
        out.push(LspServerSpec {
            id: entry.id,
            name,
            server: entry.server,
            binary,
            args: entry.args.unwrap_or_default(),
            extensions,
            language_id,
            ext_language_ids: Vec::new(),
            install,
            is_custom: true,
        });
    }
    Ok(out)
}

fn build_registry() -> (Vec<LspServerSpec>, Option<String>) {
    let mut specs = builtins::builtin_servers();
    let mut err_out = None;
    match load_custom_entries() {
        Ok(customs) => {
            for custom in customs {
                if let Some(pos) = specs.iter().position(|s| s.id == custom.id) {
                    specs[pos] = custom;
                } else {
                    specs.push(custom);
                }
            }
        }
        Err(err) => err_out = Some(err),
    }
    (specs, err_out)
}

static REGISTRY: OnceLock<RwLock<Vec<LspServerSpec>>> = OnceLock::new();

fn registry_lock() -> &'static RwLock<Vec<LspServerSpec>> {
    REGISTRY.get_or_init(|| {
        let (specs, _) = build_registry();
        RwLock::new(specs)
    })
}

pub fn reload_registry() -> Result<usize, String> {
    let (specs, err) = build_registry();
    let count = specs.len();
    if let Ok(mut guard) = registry_lock().write() {
        *guard = specs;
    }
    if let Some(e) = err {
        return Err(e);
    }
    Ok(count)
}

pub fn all_servers() -> Vec<LspServerSpec> {
    registry_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn find_spec_by_id(id: &str) -> Option<LspServerSpec> {
    registry_lock()
        .read()
        .ok()?
        .iter()
        .find(|s| s.id == id)
        .cloned()
}

pub fn find_spec_for_path(path: &Path) -> Option<LspServerSpec> {
    registry_lock()
        .read()
        .ok()?
        .iter()
        .find(|s| s.matches_path(path))
        .cloned()
}
