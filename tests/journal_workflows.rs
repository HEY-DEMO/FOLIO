use std::sync::Arc;

use chrono::NaiveDate;
use git2::Repository;

use notepad::app::journal::{create_daily_journal, journal_file_path, week_days_for};
use notepad::app::sync::SyncCoordinator;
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
fn daily_journal_creates_syncs_and_appears_in_second_device_week_strip() {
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

    let dec26 = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
    let loaded = create_daily_journal(&folder_a, dec26).unwrap();
    let mut note = Note::from_loaded(
        NoteId(1),
        loaded.path,
        &loaded.raw_text,
        LineEnding::Lf,
        loaded.mtime,
    );
    note.mutate_buffer(|buf| {
        let end = buf.len_bytes();
        buf.replace_range(Some(end..end), "- Shipped Journals view");
    });
    let new_mtime = write_note(
        note.path.as_ref().unwrap(),
        &note.buffer().export_text(),
        note.last_saved_mtime,
        false,
    )
    .unwrap();
    note.mark_saved(journal_file_path(&folder_a, dec26), new_mtime);
    coord_a.sync_now(&cfg_a).unwrap();

    // Device B pulls and verifies the week strip & journal content
    coord_b.sync_now(&cfg_b).unwrap();
    let days_b = week_days_for(dec26, dec26, &folder_b);
    assert!(days_b[6].has_journal);

    let loaded_b = read_note(&journal_file_path(&folder_b, dec26)).unwrap();
    assert!(loaded_b.raw_text.contains("- Shipped Journals view"));
}
