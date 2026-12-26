use std::fs;
use std::thread::sleep;
use std::time::Duration;

use notepad::core::buffer::LineEnding;
use notepad::core::markdown::TokenKind;
use notepad::core::note::{Note, NoteId};
use notepad::storage::error::StorageError;
use notepad::storage::file_io::{read_note, write_note};

#[test]
fn note_roundtrip_preserves_crlf_and_tracks_undo_dirty_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("roadmap.md");
    fs::write(&path, "# Roadmap\r\n- [x] Init `core`\r\n").unwrap();

    let loaded = read_note(&path).unwrap();
    let mut note = Note::from_loaded(
        NoteId(1),
        loaded.path,
        &loaded.raw_text,
        LineEnding::Lf,
        loaded.mtime,
    );

    assert!(!note.is_dirty());
    assert_eq!(note.buffer().line_ending(), LineEnding::Crlf);
    assert!(
        note.highlights()
            .line(1)
            .unwrap()
            .segments
            .iter()
            .any(|s| s.kind == TokenKind::InlineCode)
    );

    note.mutate_buffer(|buf| {
        let end = buf.len_bytes();
        buf.replace_range(Some(end..end), "x");
    });
    assert!(note.is_dirty());

    note.mutate_buffer(|buf| {
        assert!(buf.undo());
    });
    assert!(!note.is_dirty());

    note.mutate_buffer(|buf| {
        assert!(buf.redo());
    });
    assert!(note.is_dirty());

    let new_mtime = write_note(
        note.path.as_ref().unwrap(),
        &note.buffer().export_text(),
        note.last_saved_mtime,
        false,
    )
    .unwrap();
    note.mark_saved(path.clone(), new_mtime);
    assert!(!note.is_dirty());

    let disk = fs::read_to_string(&path).unwrap();
    assert!(disk.contains("\r\n"));
    assert!(disk.ends_with('x'));
}

#[test]
fn external_disk_edit_requires_forced_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meeting.md");
    let mtime = write_note(&path, "v1", None, false).unwrap();

    let loaded = read_note(&path).unwrap();
    let mut note = Note::from_loaded(
        NoteId(2),
        loaded.path,
        &loaded.raw_text,
        LineEnding::Lf,
        mtime,
    );

    sleep(Duration::from_millis(25));
    fs::write(&path, "v2 from git").unwrap();

    note.mutate_buffer(|buf| buf.replace_range(None, "local"));
    let err = write_note(
        note.path.as_ref().unwrap(),
        &note.buffer().export_text(),
        note.last_saved_mtime,
        false,
    )
    .unwrap_err();
    assert!(matches!(err, StorageError::ModifiedOnDisk(_)));

    let updated = write_note(
        note.path.as_ref().unwrap(),
        &note.buffer().export_text(),
        note.last_saved_mtime,
        true,
    );
    assert!(updated.is_ok());
}
