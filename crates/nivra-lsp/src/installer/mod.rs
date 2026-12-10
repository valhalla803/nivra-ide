mod backends;

use crate::registry::{find_server_binary, LspServerSpec};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Clone, Debug)]
pub enum InstallEvent {
    Progress { id: String, message: String },
    Finished { id: String, binary: PathBuf },
    Failed { id: String, error: String },
    Uninstalled { id: String },
}

pub struct LspInstaller {
    tx: Sender<InstallEvent>,
    rx: Receiver<InstallEvent>,
    in_progress: HashSet<String>,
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

    pub fn is_installing(&self, id: &str) -> bool {
        self.in_progress.contains(id)
    }

    pub fn install(&mut self, spec: LspServerSpec) -> bool {
        if self.in_progress.contains(&spec.id) {
            return false;
        }

        self.in_progress.insert(spec.id.clone());
        let tx = self.tx.clone();

        thread::spawn(move || {
            let id = spec.id.clone();
            if let Some(binary) = find_server_binary(&spec) {
                let _ = tx.send(InstallEvent::Finished { id, binary });
                return;
            }

            let result = backends::install_server(&spec, &tx);

            match result {
                Ok(binary) => {
                    let _ = tx.send(InstallEvent::Finished { id, binary });
                }
                Err(error) => {
                    let _ = tx.send(InstallEvent::Failed { id, error });
                }
            }
        });
        true
    }

    pub fn uninstall(&mut self, spec: &LspServerSpec) -> Result<(), String> {
        if self.in_progress.contains(&spec.id) {
            return Err("Installation currently in progress".to_string());
        }
        let dir = spec.local_install_dir();
        if !dir.exists() {
            return Err("Not installed in NIVRA local directory (system or Mason binary)".to_string());
        }
        fs::remove_dir_all(&dir)
            .map_err(|e| format!("Failed to remove {}: {}", dir.display(), e))?;
        let _ = self.tx.send(InstallEvent::Uninstalled {
            id: spec.id.clone(),
        });
        Ok(())
    }

    pub fn poll_events(&mut self) -> Vec<InstallEvent> {
        let mut events = Vec::new();
        for event in self.rx.try_iter() {
            match &event {
                InstallEvent::Finished { id, .. }
                | InstallEvent::Failed { id, .. }
                | InstallEvent::Uninstalled { id } => {
                    self.in_progress.remove(id);
                }
                InstallEvent::Progress { .. } => {}
            }
            events.push(event);
        }
        events
    }
}
