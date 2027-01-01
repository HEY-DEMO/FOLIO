use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::error::StorageError;
use super::platform::canonical_path_key;

/// Appends `.md` when the user omits a file extension in Save As.
pub fn ensure_markdown_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.with_extension("md")
    } else {
        path
    }
}

/// Raw file payload returned by `read_note`.
#[derive(Clone, Debug)]
pub struct LoadedFile {
    pub path: PathBuf,
    pub raw_text: String,
    pub mtime: Option<SystemTime>,
}

/// Reads a UTF-8 `.md` file from disk and captures its modification timestamp.
pub fn read_note(path: &Path) -> Result<LoadedFile, StorageError> {
    let bytes = fs::read(path).map_err(|e| StorageError::from_io(path, e))?;
    let raw_text = String::from_utf8(bytes).map_err(|_| StorageError::InvalidUtf8(path.to_path_buf()))?;
    let raw_text = raw_text
        .strip_prefix('\u{FEFF}')
        .map(str::to_owned)
        .unwrap_or(raw_text);
    let mtime = fs::metadata(path).ok().and_then(|m| m.modified().ok());
    Ok(LoadedFile {
        path: canonical_path_key(path),
        raw_text,
        mtime,
    })
}

/// Writes UTF-8 text to `path`, verifying external `mtime` unless `force` is true.
pub fn write_note(
    path: &Path,
    contents: &str,
    expected_mtime: Option<SystemTime>,
    force: bool,
) -> Result<Option<SystemTime>, StorageError> {
    if !force
        && let Some(expected) = expected_mtime
        && let Ok(meta) = fs::metadata(path)
        && let Ok(current) = meta.modified()
        && current != expected
    {
        return Err(StorageError::ModifiedOnDisk(path.to_path_buf()));
    }

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| StorageError::from_io(path, e))?;
    }

    fs::write(path, contents.as_bytes()).map_err(|e| StorageError::from_io(path, e))?;
    let new_mtime = fs::metadata(path).ok().and_then(|m| m.modified().ok());
    Ok(new_mtime)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;
    use std::time::Duration;

    #[test]
    fn rejects_non_utf8_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("binary.md");
        fs::write(&path, [0xff, 0xfe, 0x00, 0x01]).unwrap();

        let err = read_note(&path).unwrap_err();
        assert!(matches!(err, StorageError::InvalidUtf8(_)));
    }

    #[test]
    fn detects_external_modification_unless_forced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.md");
        let mtime1 = write_note(&path, "first", None, false).unwrap();

        sleep(Duration::from_millis(25));
        fs::write(&path, "external edit").unwrap();

        let conflict = write_note(&path, "mine", mtime1, false).unwrap_err();
        assert!(matches!(conflict, StorageError::ModifiedOnDisk(_)));

        let forced = write_note(&path, "mine", mtime1, true);
        assert!(forced.is_ok());
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    }

    #[test]
    fn appends_md_extension_only_when_missing() {
        assert_eq!(
            ensure_markdown_extension(PathBuf::from("C:/Notes/test")),
            PathBuf::from("C:/Notes/test.md")
        );
        assert_eq!(
            ensure_markdown_extension(PathBuf::from("C:/Notes/plan.markdown")),
            PathBuf::from("C:/Notes/plan.markdown")
        );
        assert_eq!(
            ensure_markdown_extension(PathBuf::from("C:/Notes/notes.txt")),
            PathBuf::from("C:/Notes/notes.txt")
        );
    }
}
