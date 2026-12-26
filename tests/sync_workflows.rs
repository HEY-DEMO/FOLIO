use std::fs;
use std::sync::Arc;

use git2::Repository;

use notepad::app::sync::{SyncCoordinator, reconcile_pull_with_notes};
use notepad::core::buffer::LineEnding;
use notepad::core::note::{Note, NoteId};
use notepad::storage::config_store::{AuthMode, SyncConfig};
use notepad::storage::credentials::TokenStore;
use notepad::storage::error::StorageError;
use notepad::storage::file_io::{read_note, write_note};
use notepad::storage::github_api::{DeviceCodePrompt, DeviceTokenPoll, GitHubClient, GitHubUser, RepoInfo};

#[derive(Default)]
struct MemoryTokens {
    token: std::sync::Mutex<Option<String>>,
}

impl TokenStore for MemoryTokens {
    fn get_token(&self) -> Result<Option<String>, StorageError> {
        Ok(self.token.lock().unwrap().clone())
    }
    fn set_token(&self, token: &str) -> Result<(), StorageError> {
        *self.token.lock().unwrap() = Some(token.to_owned());
        Ok(())
    }
    fn delete_token(&self) -> Result<(), StorageError> {
        *self.token.lock().unwrap() = None;
        Ok(())
    }
}

struct StubGitHub {
    remote_url: String,
    login: String,
}

impl GitHubClient for StubGitHub {
    fn start_device_flow(&self, _client_id: &str) -> Result<DeviceCodePrompt, StorageError> {
        unreachable!()
    }
    fn poll_device_token(&self, _client_id: &str, _device_code: &str) -> Result<DeviceTokenPoll, StorageError> {
        unreachable!()
    }
    fn get_authenticated_user(&self, _token: &str) -> Result<GitHubUser, StorageError> {
        Ok(GitHubUser {
            login: self.login.clone(),
            name: Some(self.login.clone()),
            email: Some(format!("{}@users.noreply.github.com", self.login)),
        })
    }
    fn ensure_private_repo(&self, _token: &str, owner: &str, repo_name: &str) -> Result<RepoInfo, StorageError> {
        Ok(RepoInfo {
            full_name: format!("{owner}/{repo_name}"),
            clone_url: self.remote_url.clone(),
            created: false,
        })
    }
}

#[test]
fn two_device_sync_reloads_clean_note_and_protects_dirty_note() {
    let dir = tempfile::tempdir().unwrap();
    let remote_dir = dir.path().join("remote.git");
    let remote_repo = Repository::init_bare(&remote_dir).unwrap();
    remote_repo.set_head("refs/heads/main").unwrap();

    let gh = Arc::new(StubGitHub {
        remote_url: remote_dir.to_str().unwrap().to_owned(),
        login: "alice".to_owned(),
    });

    // Device A connects and saves two notes
    let folder_a = dir.path().join("device_a");
    let coord_a = SyncCoordinator::new(gh.clone(), Arc::new(MemoryTokens::default()));
    coord_a
        .connect_with_pat("tok_a", &folder_a, "markdown-notepad-notes")
        .unwrap();
    let cfg_a = SyncConfig {
        sync_folder: Some(folder_a.clone()),
        repo_name: "markdown-notepad-notes".to_owned(),
        github_username: Some("alice".to_owned()),
        auth_mode: Some(AuthMode::PersonalAccessToken),
        ..SyncConfig::default()
    };

    write_note(&folder_a.join("clean.md"), "initial clean\n", None, false).unwrap();
    write_note(&folder_a.join("dirty.md"), "initial dirty\n", None, false).unwrap();
    coord_a.sync_now(&cfg_a).unwrap();

    // Device B connects and opens both notes
    let folder_b = dir.path().join("device_b");
    let coord_b = SyncCoordinator::new(gh, Arc::new(MemoryTokens::default()));
    coord_b
        .connect_with_pat("tok_b", &folder_b, "markdown-notepad-notes")
        .unwrap();
    let cfg_b = SyncConfig {
        sync_folder: Some(folder_b.clone()),
        repo_name: "markdown-notepad-notes".to_owned(),
        github_username: Some("alice".to_owned()),
        auth_mode: Some(AuthMode::PersonalAccessToken),
        ..SyncConfig::default()
    };

    let loaded_clean = read_note(&folder_b.join("clean.md")).unwrap();
    let mut note_clean = Note::from_loaded(
        NoteId(1),
        loaded_clean.path,
        &loaded_clean.raw_text,
        LineEnding::Lf,
        loaded_clean.mtime,
    );
    let loaded_dirty = read_note(&folder_b.join("dirty.md")).unwrap();
    let mut note_dirty = Note::from_loaded(
        NoteId(2),
        loaded_dirty.path,
        &loaded_dirty.raw_text,
        LineEnding::Lf,
        loaded_dirty.mtime,
    );
    // User starts typing in dirty.md without saving
    note_dirty.mutate_buffer(|buf| {
        let end = buf.len_bytes();
        buf.replace_range(Some(end..end), "unsaved local edit\n");
    });

    // Device A updates both files and pushes
    fs::write(folder_a.join("clean.md"), "updated from A\n").unwrap();
    fs::write(folder_a.join("dirty.md"), "remote change\n").unwrap();
    coord_a.sync_now(&cfg_a).unwrap();

    // Device B pulls and reconciles open notes
    let report = coord_b.sync_now(&cfg_b).unwrap();
    let reconcile = reconcile_pull_with_notes(&report.pull, [&mut note_clean, &mut note_dirty]).unwrap();

    assert_eq!(note_clean.buffer().text(), "updated from A\n");
    assert!(!note_clean.is_dirty());
    assert_eq!(reconcile.reloaded_paths.len(), 1);

    assert_eq!(
        note_dirty.buffer().text(),
        "initial dirty\nunsaved local edit\n"
    );
    assert!(note_dirty.is_dirty());
    assert_eq!(reconcile.skipped_dirty_paths.len(), 1);
}

#[test]
fn two_device_overlapping_saves_produce_conflict_copy_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let remote_dir = dir.path().join("remote.git");
    let remote_repo = Repository::init_bare(&remote_dir).unwrap();
    remote_repo.set_head("refs/heads/main").unwrap();

    let gh = Arc::new(StubGitHub {
        remote_url: remote_dir.to_str().unwrap().to_owned(),
        login: "alice".to_owned(),
    });

    let folder_a = dir.path().join("device_a");
    let coord_a = SyncCoordinator::new(gh.clone(), Arc::new(MemoryTokens::default()));
    coord_a
        .connect_with_pat("tok_a", &folder_a, "markdown-notepad-notes")
        .unwrap();
    let cfg_a = SyncConfig {
        sync_folder: Some(folder_a.clone()),
        repo_name: "markdown-notepad-notes".to_owned(),
        github_username: Some("alice".to_owned()),
        auth_mode: Some(AuthMode::PersonalAccessToken),
        ..SyncConfig::default()
    };
    write_note(&folder_a.join("journal.md"), "day 1\n", None, false).unwrap();
    coord_a.sync_now(&cfg_a).unwrap();

    let folder_b = dir.path().join("device_b");
    let coord_b = SyncCoordinator::new(gh, Arc::new(MemoryTokens::default()));
    coord_b
        .connect_with_pat("tok_b", &folder_b, "markdown-notepad-notes")
        .unwrap();
    let cfg_b = SyncConfig {
        sync_folder: Some(folder_b.clone()),
        repo_name: "markdown-notepad-notes".to_owned(),
        github_username: Some("alice".to_owned()),
        auth_mode: Some(AuthMode::PersonalAccessToken),
        ..SyncConfig::default()
    };

    // Both devices edit line 1 independently
    fs::write(folder_a.join("journal.md"), "day 1 from A\n").unwrap();
    coord_a.sync_now(&cfg_a).unwrap();

    fs::write(folder_b.join("journal.md"), "day 1 from B\n").unwrap();
    let report = coord_b.sync_now(&cfg_b).unwrap();

    assert_eq!(
        fs::read_to_string(folder_b.join("journal.md")).unwrap(),
        "day 1 from B\n"
    );
    assert_eq!(report.pull.conflict_copies.len(), 1);
    assert_eq!(
        fs::read_to_string(&report.pull.conflict_copies[0]).unwrap(),
        "day 1 from A\n"
    );
}
