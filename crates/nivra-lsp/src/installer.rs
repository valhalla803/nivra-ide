use crate::registry::{find_in_path, find_server_binary, lsp_root_dir, LspLanguage};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Clone, Debug)]
pub enum InstallEvent {
    Progress { lang: LspLanguage, message: String },
    Finished { lang: LspLanguage, binary: PathBuf },
    Failed { lang: LspLanguage, error: String },
}

pub struct LspInstaller {
    tx: Sender<InstallEvent>,
    rx: Receiver<InstallEvent>,
    in_progress: HashSet<LspLanguage>,
}

impl LspInstaller {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            in_progress: HashSet::new(),
        }
    }

    pub fn is_installing(&self, lang: LspLanguage) -> bool {
        self.in_progress.contains(&lang)
    }

    pub fn install(&mut self, lang: LspLanguage) -> bool {
        if self.in_progress.contains(&lang) {
            return false;
        }

        self.in_progress.insert(lang);
        let tx = self.tx.clone();

        thread::spawn(move || {
            if let Some(binary) = find_server_binary(lang) {
                let _ = tx.send(InstallEvent::Finished { lang, binary });
                return;
            }

            let result = match lang {
                LspLanguage::Rust => install_rust_analyzer(&tx),
                LspLanguage::Python => install_pyright(&tx),
            };

            match result {
                Ok(binary) => {
                    let _ = tx.send(InstallEvent::Finished { lang, binary });
                }
                Err(error) => {
                    let _ = tx.send(InstallEvent::Failed { lang, error });
                }
            }
        });
        true
    }

    pub fn poll_events(&mut self) -> Vec<InstallEvent> {
        let mut events = Vec::new();
        for event in self.rx.try_iter() {
            match &event {
                InstallEvent::Finished { lang, .. } | InstallEvent::Failed { lang, .. } => {
                    self.in_progress.remove(lang);
                }
                InstallEvent::Progress { .. } => {}
            }
            events.push(event);
        }
        events
    }
}

fn send_progress(tx: &Sender<InstallEvent>, lang: LspLanguage, msg: &str) {
    let _ = tx.send(InstallEvent::Progress {
        lang,
        message: msg.to_string(),
    });
}

fn best_error_line(stderr: &[u8], fallback: &str) -> String {
    let text = String::from_utf8_lossy(stderr);
    let non_empty: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    non_empty
        .iter()
        .rev()
        .find(|l| {
            let low = l.to_lowercase();
            low.contains("error") || low.contains("fatal") || low.contains("failed")
        })
        .or_else(|| non_empty.last())
        .copied()
        .unwrap_or(fallback)
        .to_string()
}

fn install_rust_analyzer(tx: &Sender<InstallEvent>) -> Result<PathBuf, String> {
    let mut last_err: Option<String> = None;

    if find_in_path("rustup").is_some() {
        send_progress(tx, LspLanguage::Rust, "Installing rust-analyzer via rustup...");
        let out = Command::new("rustup")
            .args(["component", "add", "rust-analyzer"])
            .output()
            .map_err(|e| format!("Failed to run rustup: {}", e))?;

        if out.status.success() {
            if let Some(bin) = find_server_binary(LspLanguage::Rust) {
                return Ok(bin);
            }
        } else {
            last_err = Some(format!(
                "rustup failed: {}",
                best_error_line(&out.stderr, "unknown error")
            ));
        }
    }

    // Fallback: download the prebuilt binary directly into nivra's local lsp folder.
    let target = rust_analyzer_target().ok_or_else(|| {
        last_err
            .clone()
            .unwrap_or_else(|| "Unsupported platform for automatic rust-analyzer download".to_string())
    })?;

    if find_in_path("curl").is_none() || find_in_path("gunzip").is_none() {
        return Err(last_err.unwrap_or_else(|| {
            "Need rustup, or curl + gunzip to install rust-analyzer".to_string()
        }));
    }

    let dir = lsp_root_dir().join("rust-analyzer");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create directory: {}", e))?;

    let bin_name = if cfg!(windows) {
        "rust-analyzer.exe"
    } else {
        "rust-analyzer"
    };
    let gz_path = dir.join(format!("{}.gz", bin_name));
    let bin_path = dir.join(bin_name);
    let url = format!(
        "https://github.com/rust-lang/rust-analyzer/releases/latest/download/rust-analyzer-{}.gz",
        target
    );

    send_progress(tx, LspLanguage::Rust, "Downloading rust-analyzer release...");
    let dl = Command::new("curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(&gz_path)
        .arg(&url)
        .output()
        .map_err(|e| format!("Failed to run curl: {}", e))?;

    if !dl.status.success() {
        let _ = fs::remove_file(&gz_path);
        return Err(format!(
            "Failed to download rust-analyzer: {}",
            best_error_line(&dl.stderr, "network error")
        ));
    }

    send_progress(tx, LspLanguage::Rust, "Extracting rust-analyzer...");
    let unzip = Command::new("gunzip")
        .arg("-f")
        .arg(&gz_path)
        .output()
        .map_err(|e| format!("Failed to run gunzip: {}", e))?;

    if !unzip.status.success() {
        let _ = fs::remove_file(&gz_path);
        return Err(format!(
            "Failed to extract rust-analyzer: {}",
            best_error_line(&unzip.stderr, "extraction error")
        ));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&bin_path, perms)
            .map_err(|e| format!("Failed to mark binary executable: {}", e))?;
    }

    Ok(bin_path)
}

fn rust_analyzer_target() -> Option<&'static str> {
    match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "linux") => Some("x86_64-unknown-linux-gnu"),
        ("aarch64", "linux") => Some("aarch64-unknown-linux-gnu"),
        ("x86_64", "macos") => Some("x86_64-apple-darwin"),
        ("aarch64", "macos") => Some("aarch64-apple-darwin"),
        ("x86_64", "windows") => Some("x86_64-pc-windows-msvc"),
        ("aarch64", "windows") => Some("aarch64-pc-windows-msvc"),
        _ => None,
    }
}

fn install_pyright(tx: &Sender<InstallEvent>) -> Result<PathBuf, String> {
    let dir = lsp_root_dir().join("pyright");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create directory: {}", e))?;

    let mut last_err: Option<String> = None;

    if find_in_path("npm").is_some() {
        send_progress(tx, LspLanguage::Python, "Installing pyright via npm...");
        let out = Command::new("npm")
            .args(["install", "--no-audit", "--no-fund", "--prefix"])
            .arg(&dir)
            .arg("pyright")
            .output()
            .map_err(|e| format!("Failed to run npm: {}", e))?;

        if out.status.success() {
            let bin_name = if cfg!(windows) {
                "pyright-langserver.cmd"
            } else {
                "pyright-langserver"
            };
            let bin = dir.join("node_modules").join(".bin").join(bin_name);
            if bin.is_file() {
                return Ok(bin);
            }
        } else {
            last_err = Some(format!(
                "npm install failed: {}",
                best_error_line(&out.stderr, "unknown error")
            ));
        }
    }

    let python_cmd = if find_in_path("python3").is_some() {
        Some("python3")
    } else if find_in_path("python").is_some() {
        Some("python")
    } else {
        None
    };

    if let Some(py) = python_cmd {
        let venv = dir.join("venv");
        send_progress(tx, LspLanguage::Python, "Creating Python venv for pyright...");
        let create = Command::new(py)
            .args(["-m", "venv"])
            .arg(&venv)
            .output()
            .map_err(|e| format!("Failed to create venv: {}", e))?;

        if !create.status.success() {
            return Err(format!(
                "Failed to create Python venv: {}",
                best_error_line(&create.stderr, "unknown error")
            ));
        }

        send_progress(tx, LspLanguage::Python, "Installing pyright via pip...");
        let scripts_dir = if cfg!(windows) { "Scripts" } else { "bin" };
        let pip_name = if cfg!(windows) { "pip.exe" } else { "pip" };
        let bin_name = if cfg!(windows) {
            "pyright-langserver.exe"
        } else {
            "pyright-langserver"
        };
        let pip = venv.join(scripts_dir).join(pip_name);
        let install = Command::new(&pip)
            .args(["install", "--quiet", "pyright"])
            .output()
            .map_err(|e| format!("Failed to run pip: {}", e))?;

        if install.status.success() {
            let bin = venv.join(scripts_dir).join(bin_name);
            if bin.is_file() {
                return Ok(bin);
            }
        } else {
            last_err = Some(format!(
                "pip install failed: {}",
                best_error_line(&install.stderr, "unknown error")
            ));
        }
    }

    Err(last_err.unwrap_or_else(|| "Need npm or python3 to install pyright".to_string()))
}
