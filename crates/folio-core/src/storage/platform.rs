use std::path::{Path, PathBuf};

use crate::core::buffer::LineEnding;

/// Resolves a stable path key for deduplicating open `Note`s.
pub fn canonical_path_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Platform default line ending for new scratch `Note`s.
pub fn default_line_ending() -> LineEnding {
    if cfg!(windows) {
        LineEnding::Crlf
    } else {
        LineEnding::Lf
    }
}

/// OS configuration directory seam for future `config.toml` support.
pub fn app_config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("markdown-notepad"))
}
