use std::collections::HashSet;
use std::path::PathBuf;

use gpui::App;

pub use folio_core::sync::*;

use crate::app::workspace::WorkspaceState;
use crate::storage::error::StorageError;
use crate::storage::git_sync::PullOutcome;
use crate::storage::platform::canonical_path_key;

pub fn apply_pull_to_workspace(
    pull: &PullOutcome,
    workspace: &WorkspaceState,
    cx: &mut App,
) -> Result<ReconcileReport, StorageError> {
    let updated_set: HashSet<PathBuf> = pull
        .updated_paths
        .iter()
        .map(|p| canonical_path_key(p))
        .collect();
    let mut report = ReconcileReport {
        conflict_copies: pull.conflict_copies.clone(),
        ..ReconcileReport::default()
    };
    if updated_set.is_empty() {
        return Ok(report);
    }
    let note_entities: Vec<_> = workspace.tabs().iter().map(|t| t.note.clone()).collect();
    for entity in note_entities {
        entity.update(cx, |note, _| {
            let _ = reconcile_single_note(note, &updated_set, &mut report);
        });
    }
    Ok(report)
}
