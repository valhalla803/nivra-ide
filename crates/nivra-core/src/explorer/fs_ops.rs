use super::FileExplorer;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

impl FileExplorer {
    pub fn create_file(&mut self, name: &str) -> io::Result<PathBuf> {
        let rel = validate_relative_path(name)?;
        let base_dir = self.target_dir();
        let full_path = base_dir.join(&rel);

        if full_path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "File or folder already exists",
            ));
        }

        if let Some(parent) = full_path.parent() {
            fs::create_dir_all(parent)?;
            self.expand_ancestors(parent);
        }

        fs::File::create(&full_path)?;
        self.rebuild()?;
        self.select_path(&full_path);
        Ok(full_path)
    }

    pub fn create_folder(&mut self, name: &str) -> io::Result<PathBuf> {
        let rel = validate_relative_path(name)?;
        let base_dir = self.target_dir();
        let full_path = base_dir.join(&rel);

        if full_path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Folder already exists",
            ));
        }

        fs::create_dir_all(&full_path)?;
        self.expand_ancestors(&full_path);
        self.rebuild()?;
        self.select_path(&full_path);
        Ok(full_path)
    }

    pub fn rename_selected(&mut self, new_name: &str) -> io::Result<(PathBuf, PathBuf)> {
        let trimmed = new_name.trim();
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed == ".."
            || trimmed.contains('/')
            || trimmed.contains('\\')
        {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid name"));
        }

        let Some(node) = self.nodes.get(self.selected).cloned() else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Nothing selected"));
        };

        let parent = node
            .path
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "No parent directory"))?;
        let new_path = parent.join(trimmed);

        if new_path == node.path {
            return Ok((node.path, new_path));
        }

        if new_path.exists() && !is_same_filesystem_entry(&node.path, &new_path) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Target already exists",
            ));
        }

        fs::rename(&node.path, &new_path)?;

        // Update expanded folder paths so open subtrees stay open after renaming.
        let updated: HashSet<PathBuf> = self
            .expanded
            .drain()
            .map(|p| {
                if let Ok(rel) = p.strip_prefix(&node.path) {
                    new_path.join(rel)
                } else {
                    p
                }
            })
            .collect();
        self.expanded = updated;

        self.rebuild()?;
        self.select_path(&new_path);
        Ok((node.path, new_path))
    }

    pub fn delete_selected(&mut self) -> io::Result<PathBuf> {
        let Some(node) = self.nodes.get(self.selected).cloned() else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "Nothing selected"));
        };

        let is_symlink = fs::symlink_metadata(&node.path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);

        if node.is_dir && !is_symlink {
            fs::remove_dir_all(&node.path)?;
        } else {
            fs::remove_file(&node.path)?;
        }

        self.expanded.retain(|p| !p.starts_with(&node.path));
        self.rebuild()?;
        Ok(node.path)
    }
}

fn is_same_filesystem_entry(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
            return ma.dev() == mb.dev() && ma.ino() == mb.ino();
        }
        false
    }
    #[cfg(not(unix))]
    {
        if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
            return ca == cb;
        }
        false
    }
}

fn validate_relative_path(raw: &str) -> io::Result<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Name cannot be empty",
        ));
    }

    let path = PathBuf::from(trimmed);
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(_) => {}
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Use a relative path without '..' or leading '/'",
                ));
            }
        }
    }
    Ok(path)
}
