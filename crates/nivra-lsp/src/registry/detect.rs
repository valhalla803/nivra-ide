use super::{InstallStrategy, LspServerSpec};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn lsp_root_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("nivra").join("lsp");
    }
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("nivra")
            .join("lsp");
    }
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(local_app_data).join("nivra").join("lsp");
    }
    PathBuf::from(".nivra").join("lsp")
}

/// Returns Neovim Mason's `bin` directory if present on the machine,
/// allowing NIVRA to automatically reuse any server installed by Mason.
pub fn mason_bin_dir() -> Option<PathBuf> {
    let base = if let Some(xdg) = env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(xdg)
    } else if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        PathBuf::from(home).join(".local").join("share")
    } else if let Some(local_app_data) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        PathBuf::from(local_app_data)
    } else {
        return None;
    };
    let bin = base.join("nvim").join("mason").join("bin");
    bin.is_dir().then_some(bin)
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn find_in_dir(dir: &Path, binary: &str) -> Option<PathBuf> {
    let candidate = dir.join(binary);
    if is_executable_file(&candidate) {
        return Some(candidate);
    }
    #[cfg(windows)]
    {
        for ext in ["exe", "cmd", "bat"] {
            let with_ext = dir.join(format!("{}.{}", binary, ext));
            if is_executable_file(&with_ext) {
                return Some(with_ext);
            }
        }
    }
    None
}

pub fn find_in_path(binary: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths) {
        if let Some(found) = find_in_dir(&dir, binary) {
            return Some(found);
        }
    }
    None
}

fn find_in_mason(binary: &str) -> Option<PathBuf> {
    let dir = mason_bin_dir()?;
    find_in_dir(&dir, binary)
}

fn is_working_binary(path: &Path) -> bool {
    Command::new(path)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn find_in_local_dir(spec: &LspServerSpec) -> Option<PathBuf> {
    let dir = spec.local_install_dir();
    if !dir.exists() {
        return None;
    }
    // Check npm node_modules/.bin
    if let Some(p) = find_in_dir(&dir.join("node_modules").join(".bin"), &spec.binary) {
        return Some(p);
    }
    // Check cargo/go bin
    if let Some(p) = find_in_dir(&dir.join("bin"), &spec.binary) {
        return Some(p);
    }
    // Check python venv
    let venv_dir = if cfg!(windows) { "Scripts" } else { "bin" };
    if let Some(p) = find_in_dir(&dir.join("venv").join(venv_dir), &spec.binary) {
        return Some(p);
    }
    // Check direct binary in local dir (rust-analyzer, zls, etc.)
    if let Some(p) = find_in_dir(&dir, &spec.binary) {
        return Some(p);
    }
    None
}

pub fn is_locally_installed(spec: &LspServerSpec) -> bool {
    find_in_local_dir(spec).is_some()
}

pub fn binary_source_label(spec: &LspServerSpec) -> Option<&'static str> {
    let (path, source) = find_server_binary_with_source(spec)?;
    let _ = path;
    Some(source)
}

pub fn find_server_binary(spec: &LspServerSpec) -> Option<PathBuf> {
    find_server_binary_with_source(spec).map(|(p, _)| p)
}

fn find_server_binary_with_source(spec: &LspServerSpec) -> Option<(PathBuf, &'static str)> {
    // Special rustup check for rust-analyzer so we skip broken rustup shims
    if matches!(spec.install, InstallStrategy::RustAnalyzer) {
        if let Ok(out) = Command::new("rustup")
            .args(["which", "rust-analyzer"])
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
                if is_executable_file(&path) && is_working_binary(&path) {
                    return Some((path, "system"));
                }
            }
        }
        if let Some(path) = find_in_path(&spec.binary) {
            if is_working_binary(&path) {
                return Some((path, "system"));
            }
        }
        if let Some(path) = find_in_mason(&spec.binary) {
            if is_working_binary(&path) {
                return Some((path, "mason"));
            }
        }
        if let Some(path) = find_in_local_dir(spec) {
            if is_working_binary(&path) {
                return Some((path, "local"));
            }
        }
        return None;
    }

    if let Some(path) = find_in_path(&spec.binary) {
        return Some((path, "system"));
    }
    if let Some(path) = find_in_mason(&spec.binary) {
        return Some((path, "mason"));
    }
    if let Some(path) = find_in_local_dir(spec) {
        return Some((path, "local"));
    }
    if matches!(spec.install, InstallStrategy::GoInstall { .. }) {
        if let Some(home) = env::var_os("HOME") {
            let gopath_bin = PathBuf::from(home).join("go").join("bin");
            if let Some(path) = find_in_dir(&gopath_bin, &spec.binary) {
                return Some((path, "system"));
            }
        }
    }
    None
}
