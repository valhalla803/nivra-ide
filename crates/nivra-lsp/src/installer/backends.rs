use super::InstallEvent;
use crate::registry::{find_in_path, find_server_binary, InstallStrategy, LspServerSpec};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::Sender;

pub(super) fn install_server(
    spec: &LspServerSpec,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    match &spec.install {
        InstallStrategy::RustAnalyzer => install_rust_analyzer(spec, tx),
        InstallStrategy::Pyright => install_pyright(spec, tx),
        InstallStrategy::Npm { packages, .. } => install_npm_packages(spec, packages, tx),
        InstallStrategy::GoInstall { package } => install_go_package(spec, package, tx),
        InstallStrategy::CargoInstall { crate_name } => install_cargo_crate(spec, crate_name, tx),
        InstallStrategy::Zls => install_zls(spec, tx),
        InstallStrategy::Command { cmd } => install_custom_command(spec, cmd, tx),
        InstallStrategy::System { hint } => Err(hint.clone()),
    }
}

fn send_progress(tx: &Sender<InstallEvent>, id: &str, msg: &str) {
    let _ = tx.send(InstallEvent::Progress {
        id: id.to_string(),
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

fn install_npm_packages(
    spec: &LspServerSpec,
    packages: &[String],
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    if find_in_path("npm").is_none() {
        return Err(format!("Need npm in PATH to install {}", spec.server));
    }
    let dir = spec.local_install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create directory: {}", e))?;

    send_progress(tx, &spec.id, &format!("Installing {} via npm...", spec.server));
    let mut cmd = Command::new("npm");
    cmd.args(["install", "--no-audit", "--no-fund", "--prefix"])
        .arg(&dir);
    for pkg in packages {
        cmd.arg(pkg);
    }
    let out = cmd.output().map_err(|e| format!("Failed to run npm: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "npm install failed: {}",
            best_error_line(&out.stderr, "unknown error")
        ));
    }
    find_server_binary(spec)
        .ok_or_else(|| format!("Installed package but binary '{}' not found", spec.binary))
}

fn install_go_package(
    spec: &LspServerSpec,
    package: &str,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    if find_in_path("go").is_none() {
        return Err(format!("Need Go (go) in PATH to install {}", spec.server));
    }
    let bin_dir = spec.local_install_dir().join("bin");
    fs::create_dir_all(&bin_dir).map_err(|e| format!("Failed to create directory: {}", e))?;

    send_progress(
        tx,
        &spec.id,
        &format!("Installing {} via go install...", spec.server),
    );
    let out = Command::new("go")
        .args(["install", package])
        .env("GOBIN", &bin_dir)
        .output()
        .map_err(|e| format!("Failed to run go: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "go install failed: {}",
            best_error_line(&out.stderr, "unknown error")
        ));
    }
    find_server_binary(spec)
        .ok_or_else(|| format!("Installed {} but binary not found", spec.server))
}

fn install_cargo_crate(
    spec: &LspServerSpec,
    crate_name: &str,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    if find_in_path("cargo").is_none() {
        return Err(format!("Need cargo in PATH to install {}", crate_name));
    }
    let dir = spec.local_install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create directory: {}", e))?;

    send_progress(
        tx,
        &spec.id,
        &format!("Installing {} via cargo...", crate_name),
    );
    let out = Command::new("cargo")
        .args(["install", crate_name, "--locked", "--root"])
        .arg(&dir)
        .output()
        .map_err(|e| format!("Failed to run cargo: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "cargo install failed: {}",
            best_error_line(&out.stderr, "unknown error")
        ));
    }
    find_server_binary(spec)
        .ok_or_else(|| format!("Installed {} but binary not found", spec.binary))
}

fn install_custom_command(
    spec: &LspServerSpec,
    cmd_str: &str,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    send_progress(tx, &spec.id, &format!("Running: {}", cmd_str));
    let out = if cfg!(windows) {
        Command::new("cmd").args(["/C", cmd_str]).output()
    } else {
        Command::new("sh").args(["-c", cmd_str]).output()
    }
    .map_err(|e| format!("Failed to run command: {}", e))?;

    if !out.status.success() {
        return Err(format!(
            "Command failed: {}",
            best_error_line(&out.stderr, "unknown error")
        ));
    }
    find_server_binary(spec)
        .ok_or_else(|| format!("Command finished but '{}' not found in PATH", spec.binary))
}

fn install_zls(spec: &LspServerSpec, tx: &Sender<InstallEvent>) -> Result<PathBuf, String> {
    let target = match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "linux") => "x86_64-linux",
        ("aarch64", "linux") => "aarch64-linux",
        ("x86_64", "macos") => "x86_64-macos",
        ("aarch64", "macos") => "aarch64-macos",
        _ => return Err("Install zls via system package manager or Mason".to_string()),
    };
    if find_in_path("curl").is_none() || find_in_path("tar").is_none() {
        return Err("Need curl + tar in PATH to download zls".to_string());
    }
    let dir = spec.local_install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create directory: {}", e))?;
    let archive = dir.join("zls.tar.xz");
    let url = format!("https://builds.zigtools.org/zls-{}-0.14.0.tar.xz", target);

    send_progress(tx, &spec.id, "Downloading zls prebuilt binary...");
    let dl = Command::new("curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(&archive)
        .arg(&url)
        .output()
        .map_err(|e| format!("Failed to run curl: {}", e))?;
    if !dl.status.success() {
        let _ = fs::remove_file(&archive);
        return Err(format!(
            "Failed to download zls: {}",
            best_error_line(&dl.stderr, "network error")
        ));
    }

    send_progress(tx, &spec.id, "Extracting zls...");
    let ex = Command::new("tar")
        .args(["-xJf"])
        .arg(&archive)
        .arg("-C")
        .arg(&dir)
        .output()
        .map_err(|e| format!("Failed to run tar: {}", e))?;
    let _ = fs::remove_file(&archive);
    if !ex.status.success() {
        return Err(format!(
            "Failed to extract zls: {}",
            best_error_line(&ex.stderr, "tar error")
        ));
    }
    find_server_binary(spec).ok_or_else(|| "Extracted zls archive but binary not found".to_string())
}

fn install_rust_analyzer(
    spec: &LspServerSpec,
    tx: &Sender<InstallEvent>,
) -> Result<PathBuf, String> {
    let mut last_err: Option<String> = None;
    if find_in_path("rustup").is_some() {
        send_progress(tx, &spec.id, "Installing rust-analyzer via rustup...");
        let out = Command::new("rustup")
            .args(["component", "add", "rust-analyzer"])
            .output()
            .map_err(|e| format!("Failed to run rustup: {}", e))?;
        if out.status.success() {
            if let Some(bin) = find_server_binary(spec) {
                return Ok(bin);
            }
        } else {
            last_err = Some(format!(
                "rustup failed: {}",
                best_error_line(&out.stderr, "unknown error")
            ));
        }
    }

    let target = match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "linux") => Some("x86_64-unknown-linux-gnu"),
        ("aarch64", "linux") => Some("aarch64-unknown-linux-gnu"),
        ("x86_64", "macos") => Some("x86_64-apple-darwin"),
        ("aarch64", "macos") => Some("aarch64-apple-darwin"),
        ("x86_64", "windows") => Some("x86_64-pc-windows-msvc"),
        ("aarch64", "windows") => Some("aarch64-pc-windows-msvc"),
        _ => None,
    }
    .ok_or_else(|| {
        last_err
            .clone()
            .unwrap_or_else(|| "Unsupported platform for automatic rust-analyzer download".to_string())
    })?;

    if find_in_path("curl").is_none() || find_in_path("gunzip").is_none() {
        return Err(last_err.unwrap_or_else(|| {
            "Need rustup, or curl + gunzip to install rust-analyzer".to_string()
        }));
    }

    let dir = spec.local_install_dir();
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

    send_progress(tx, &spec.id, "Downloading rust-analyzer release...");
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

    send_progress(tx, &spec.id, "Extracting rust-analyzer...");
    let unzip = Command::new("gunzip")
        .args(["-f"])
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
        fs::set_permissions(&bin_path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed to mark binary executable: {}", e))?;
    }
    Ok(bin_path)
}

fn install_pyright(spec: &LspServerSpec, tx: &Sender<InstallEvent>) -> Result<PathBuf, String> {
    if find_in_path("npm").is_some() {
        let pkgs = vec!["pyright".to_string()];
        if let Ok(bin) = install_npm_packages(spec, &pkgs, tx) {
            return Ok(bin);
        }
    }

    let python_cmd = if find_in_path("python3").is_some() {
        Some("python3")
    } else if find_in_path("python").is_some() {
        Some("python")
    } else {
        None
    };
    let Some(py) = python_cmd else {
        return Err("Need npm or python3 to install pyright".to_string());
    };

    let dir = spec.local_install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create directory: {}", e))?;
    let venv = dir.join("venv");

    send_progress(tx, &spec.id, "Creating Python venv for pyright...");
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

    send_progress(tx, &spec.id, "Installing pyright via pip...");
    let scripts_dir = if cfg!(windows) { "Scripts" } else { "bin" };
    let pip = venv
        .join(scripts_dir)
        .join(if cfg!(windows) { "pip.exe" } else { "pip" });
    let install = Command::new(&pip)
        .args(["install", "--quiet", "pyright"])
        .output()
        .map_err(|e| format!("Failed to run pip: {}", e))?;
    if !install.status.success() {
        return Err(format!(
            "pip install failed: {}",
            best_error_line(&install.stderr, "unknown error")
        ));
    }

    find_server_binary(spec)
        .ok_or_else(|| "pyright installed via pip but binary not found".to_string())
}
