use std::path::PathBuf;

use thiserror::Error;

/// Typed persistence and filesystem errors surfaced to the UI layer.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("file not found: {0}")]
    NotFound(PathBuf),

    #[error("permission denied: {0}")]
    PermissionDenied(PathBuf),

    #[error("file is not valid UTF-8: {0}")]
    InvalidUtf8(PathBuf),

    #[error("file was modified externally on disk: {0}")]
    ModifiedOnDisk(PathBuf),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("git sync error: {0}")]
    Git(#[from] git2::Error),

    #[error("offline: {0}")]
    Offline(String),

    #[error("sync error: {0}")]
    Sync(String),
}

impl StorageError {
    pub fn from_io(path: &std::path::Path, err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => Self::NotFound(path.to_path_buf()),
            std::io::ErrorKind::PermissionDenied => Self::PermissionDenied(path.to_path_buf()),
            _ => Self::Io(err),
        }
    }
}
