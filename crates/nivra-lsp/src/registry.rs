use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LspLanguage {
    Rust,
    Python,
}

impl LspLanguage {
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_lowercase();
        match ext.as_str() {
            "rs" => Some(Self::Rust),
            "py" => Some(Self::Python),
            _ => None,
        }
    }

    pub fn server_name(&self) -> &'static str {
        match self {
            Self::Rust => "rust-analyzer",
            Self::Python => "pyright",
        }
    }

    pub fn language_id(&self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
        }
    }

    pub fn server_args(&self) -> &'static [&'static str] {
        match self {
            Self::Rust => &[],
            Self::Python => &["--stdio"],
        }
    }
}

pub fn lsp_root_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("nivra").join("lsp");
    }
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("nivra")
            .join("lsp");
    }
    PathBuf::from(".nivra").join("lsp")
}

pub fn find_in_path(binary: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn is_working_binary(path: &Path) -> bool {
    Command::new(path)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn find_server_binary(lang: LspLanguage) -> Option<PathBuf> {
    let root = lsp_root_dir();

    match lang {
        LspLanguage::Rust => {
            if let Ok(out) = Command::new("rustup")
                .args(["which", "rust-analyzer"])
                .stderr(Stdio::null())
                .output()
            {
                if out.status.success() {
                    let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
                    if path.is_file() && is_working_binary(&path) {
                        return Some(path);
                    }
                }
            }

            if let Some(path) = find_in_path("rust-analyzer") {
                if is_working_binary(&path) {
                    return Some(path);
                }
            }

            let local = root.join("rust-analyzer").join("rust-analyzer");
            if local.is_file() && is_working_binary(&local) {
                return Some(local);
            }

            None
        }
        LspLanguage::Python => {
            if let Some(path) = find_in_path("pyright-langserver") {
                return Some(path);
            }

            let npm_local = root
                .join("pyright")
                .join("node_modules")
                .join(".bin")
                .join("pyright-langserver");
            if npm_local.is_file() {
                return Some(npm_local);
            }

            let venv_local = root
                .join("pyright")
                .join("venv")
                .join("bin")
                .join("pyright-langserver");
            if venv_local.is_file() {
                return Some(venv_local);
            }

            None
        }
    }
}
