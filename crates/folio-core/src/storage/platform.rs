use std::path::{Path, PathBuf};

use crate::core::buffer::LineEnding;

/// Resolves a stable path key for deduplicating open `Note`s.
pub fn canonical_path_key(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Canonicalizes `path` against its nearest existing ancestor so relative-prefix checks
/// remain consistent even if the leaf file or folder does not exist yet.
pub fn normalize_with_existing_ancestor(path: &Path) -> PathBuf {
    let mut suffix = Vec::new();
    let mut cur = Some(path);
    while let Some(p) = cur {
        if p.exists() {
            let mut base = canonical_path_key(p);
            for part in suffix.into_iter().rev() {
                base.push(part);
            }
            return base;
        }
        if let Some(name) = p.file_name() {
            suffix.push(name.to_os_string());
        }
        cur = p.parent();
    }
    path.to_path_buf()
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
