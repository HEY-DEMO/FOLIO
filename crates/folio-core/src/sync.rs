use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::core::note::Note;
use crate::storage::config_store::{AuthMode, SyncConfig};
#[cfg(feature = "keyring-store")]
use crate::storage::credentials::KeyringTokenStore;
use crate::storage::credentials::TokenStore;
use crate::storage::error::StorageError;
use crate::storage::file_io::read_note;
use crate::storage::git_sync::{
    PullOutcome, PushOutcome, commit_and_push, has_pending_sync, link_sync_folder, pull_and_merge,
};
use crate::storage::github_api::{GitHubClient, RepoSummary, UreqGitHubClient};
use crate::storage::platform::{canonical_path_key, default_line_ending};

pub const PERIODIC_SYNC_INTERVAL: Duration = Duration::from_secs(60);
pub const OFFLINE_RETRY_INTERVAL: Duration = Duration::from_secs(20);

pub fn next_sync_interval(status: &SyncStatus) -> Option<Duration> {
    match status {
        SyncStatus::NotConnected => None,
        SyncStatus::OfflinePending => Some(OFFLINE_RETRY_INTERVAL),
        _ => Some(PERIODIC_SYNC_INTERVAL),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncStatus {
    NotConnected,
    Syncing,
    Synced,
    PendingLocal,
    OfflinePending,
    Conflict { count: usize },
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedAccount {
    pub username: String,
    pub repo_name: String,
    pub sync_folder: PathBuf,
    pub auth_mode: AuthMode,
    pub pull_outcome: PullOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncCycleReport {
    pub pull: PullOutcome,
    pub push: PushOutcome,
    pub status: SyncStatus,
}

fn normalize_with_existing_ancestor(path: &Path) -> PathBuf {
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReconcileReport {
    pub reloaded_paths: Vec<PathBuf>,
    pub skipped_dirty_paths: Vec<PathBuf>,
    pub conflict_copies: Vec<PathBuf>,
}

pub fn reconcile_single_note(
    note: &mut Note,
    updated_set: &HashSet<PathBuf>,
    report: &mut ReconcileReport,
) -> Result<(), StorageError> {
    let Some(path) = note.path.clone() else {
        return Ok(());
    };
    if !updated_set.contains(&canonical_path_key(&path)) {
        return Ok(());
    }
    if note.is_dirty() {
        report.skipped_dirty_paths.push(path);
    } else {
        let loaded = read_note(&path)?;
        note.reload_from_disk(&loaded.raw_text, default_line_ending(), loaded.mtime);
        report.reloaded_paths.push(path);
    }
    Ok(())
}

pub fn reconcile_pull_with_notes<'a>(
    pull: &PullOutcome,
    open_notes: impl IntoIterator<Item = &'a mut Note>,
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
    for note in open_notes {
        reconcile_single_note(note, &updated_set, &mut report)?;
    }
    Ok(report)
}

pub fn is_path_in_sync_folder(sync_folder: &Path, note_path: &Path) -> bool {
    let base = normalize_with_existing_ancestor(sync_folder);
    let target = normalize_with_existing_ancestor(note_path);
    target.starts_with(base)
}

pub trait SyncBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn link(
        &self,
        sync_folder: &Path,
        remote_url: &str,
        token: Option<&str>,
        author_name: &str,
        author_email: &str,
    ) -> Result<PullOutcome, StorageError>;
    fn pull(
        &self,
        sync_folder: &Path,
        token: Option<&str>,
        author_name: &str,
        author_email: &str,
    ) -> Result<PullOutcome, StorageError>;
    fn push(
        &self,
        sync_folder: &Path,
        token: Option<&str>,
        author_name: &str,
        author_email: &str,
    ) -> Result<PushOutcome, StorageError>;
    fn has_pending(&self, sync_folder: &Path) -> Result<bool, StorageError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GitHubGitSyncBackend;

impl SyncBackend for GitHubGitSyncBackend {
    fn name(&self) -> &'static str {
        "github-git2"
    }

    fn link(
        &self,
        sync_folder: &Path,
        remote_url: &str,
        token: Option<&str>,
        author_name: &str,
        author_email: &str,
    ) -> Result<PullOutcome, StorageError> {
        link_sync_folder(sync_folder, remote_url, token, author_name, author_email)
    }

    fn pull(
        &self,
        sync_folder: &Path,
        token: Option<&str>,
        author_name: &str,
        author_email: &str,
    ) -> Result<PullOutcome, StorageError> {
        pull_and_merge(sync_folder, token, author_name, author_email)
    }

    fn push(
        &self,
        sync_folder: &Path,
        token: Option<&str>,
        author_name: &str,
        author_email: &str,
    ) -> Result<PushOutcome, StorageError> {
        commit_and_push(sync_folder, token, author_name, author_email)
    }

    fn has_pending(&self, sync_folder: &Path) -> Result<bool, StorageError> {
        has_pending_sync(sync_folder)
    }
}

#[derive(Clone)]
pub struct SyncCoordinator {
    github: Arc<dyn GitHubClient>,
    tokens: Arc<dyn TokenStore>,
    backend: Arc<dyn SyncBackend>,
}

impl SyncCoordinator {
    #[cfg(feature = "keyring-store")]
    pub fn default_production() -> Self {
        Self::new(
            Arc::new(UreqGitHubClient::new()),
            Arc::new(KeyringTokenStore),
        )
    }

    pub fn with_token_store(tokens: Arc<dyn TokenStore>) -> Self {
        Self::new(Arc::new(UreqGitHubClient::new()), tokens)
    }

    pub fn has_stored_token(&self) -> bool {
        matches!(self.tokens.get_token(), Ok(Some(_)))
    }

    pub fn launch_pull(&self, config: &SyncConfig) -> Result<SyncCycleReport, StorageError> {
        let (sync_folder, token, author_name, author_email) = self.sync_context(config)?;
        match self
            .backend
            .pull(sync_folder, Some(&token), &author_name, &author_email)
        {
            Ok(pull) => {
                let push = self
                    .backend
                    .push(sync_folder, Some(&token), &author_name, &author_email)?;
                Ok(Self::report_from_outcomes(pull, push))
            }
            Err(StorageError::Offline(_)) => Ok(SyncCycleReport {
                pull: PullOutcome::default(),
                push: PushOutcome::CommittedLocallyOffline {
                    commit_created: false,
                },
                status: SyncStatus::OfflinePending,
            }),
            Err(err) => Err(err),
        }
    }

    pub fn new(github: Arc<dyn GitHubClient>, tokens: Arc<dyn TokenStore>) -> Self {
        Self::with_backend(github, tokens, Arc::new(GitHubGitSyncBackend))
    }

    pub fn with_backend(
        github: Arc<dyn GitHubClient>,
        tokens: Arc<dyn TokenStore>,
        backend: Arc<dyn SyncBackend>,
    ) -> Self {
        Self {
            github,
            tokens,
            backend,
        }
    }

    pub fn backend_name(&self) -> &'static str {
        self.backend.name()
    }

    fn finish_connection(
        &self,
        token: &str,
        sync_folder: &Path,
        repo_name: &str,
        auth_mode: AuthMode,
    ) -> Result<ConnectedAccount, StorageError> {
        let user = self.github.get_authenticated_user(token)?;
        let repo_info = self.github.ensure_private_repo(token, &user.login, repo_name)?;
        let author_name = user.name.unwrap_or_else(|| user.login.clone());
        let author_email = user
            .email
            .unwrap_or_else(|| format!("{}@users.noreply.github.com", user.login));

        let pull_outcome = self.backend.link(
            sync_folder,
            &repo_info.clone_url,
            Some(token),
            &author_name,
            &author_email,
        )?;
        self.tokens.set_token(token)?;

        Ok(ConnectedAccount {
            username: user.login,
            repo_name: repo_name.to_owned(),
            sync_folder: sync_folder.to_path_buf(),
            auth_mode,
            pull_outcome,
        })
    }

    pub fn list_private_repos(
        &self,
        pat: &str,
    ) -> Result<(String, Vec<RepoSummary>), StorageError> {
        let trimmed = pat.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Sync(
                "personal access token cannot be empty".to_owned(),
            ));
        }
        let user = self.github.get_authenticated_user(trimmed)?;
        let repos = self.github.list_owner_private_repos(trimmed)?;
        Ok((user.login, repos))
    }

    pub fn connect_with_pat(
        &self,
        pat: &str,
        sync_folder: &Path,
        repo_name: &str,
    ) -> Result<ConnectedAccount, StorageError> {
        let trimmed = pat.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Sync(
                "personal access token cannot be empty".to_owned(),
            ));
        }
        self.finish_connection(trimmed, sync_folder, repo_name, AuthMode::PersonalAccessToken)
    }

    pub fn disconnect(&self, config: &mut SyncConfig) -> Result<(), StorageError> {
        self.tokens.delete_token()?;
        config.github_username = None;
        config.auth_mode = None;
        Ok(())
    }

    fn sync_context<'a>(
        &self,
        config: &'a SyncConfig,
    ) -> Result<(&'a Path, String, String, String), StorageError> {
        let sync_folder = config
            .sync_folder
            .as_deref()
            .ok_or_else(|| StorageError::Sync("SyncFolder is not configured".to_owned()))?;
        let token = self
            .tokens
            .get_token()?
            .ok_or_else(|| StorageError::Sync("GitHub account is not connected".to_owned()))?;
        let username = config
            .github_username
            .clone()
            .unwrap_or_else(|| "notepad".to_owned());
        let email = format!("{username}@users.noreply.github.com");
        Ok((sync_folder, token, username, email))
    }

    fn report_from_outcomes(pull: PullOutcome, push: PushOutcome) -> SyncCycleReport {
        let status = if !pull.conflict_copies.is_empty() {
            SyncStatus::Conflict {
                count: pull.conflict_copies.len(),
            }
        } else if matches!(push, PushOutcome::CommittedLocallyOffline { .. }) {
            SyncStatus::OfflinePending
        } else {
            SyncStatus::Synced
        };
        SyncCycleReport { pull, push, status }
    }

    pub fn sync_debounced_if_dirty(
        &self,
        config: &SyncConfig,
        pending_local: bool,
    ) -> Result<Option<SyncCycleReport>, StorageError> {
        if !pending_local {
            return Ok(None);
        }
        let (sync_folder, token, author_name, author_email) = self.sync_context(config)?;
        let mut push = self
            .backend
            .push(sync_folder, Some(&token), &author_name, &author_email)?;
        let mut pull = PullOutcome::default();
        if matches!(push, PushOutcome::RemoteAhead) {
            pull = self
                .backend
                .pull(sync_folder, Some(&token), &author_name, &author_email)?;
            push = self
                .backend
                .push(sync_folder, Some(&token), &author_name, &author_email)?;
        }
        Ok(Some(Self::report_from_outcomes(pull, push)))
    }

    pub fn sync_now(&self, config: &SyncConfig) -> Result<SyncCycleReport, StorageError> {
        let (sync_folder, token, author_name, author_email) = self.sync_context(config)?;
        let mut push = self
            .backend
            .push(sync_folder, Some(&token), &author_name, &author_email)?;
        let pull = match self
            .backend
            .pull(sync_folder, Some(&token), &author_name, &author_email)
        {
            Ok(pull) => pull,
            Err(StorageError::Offline(_)) => {
                return Ok(SyncCycleReport {
                    pull: PullOutcome::default(),
                    push,
                    status: SyncStatus::OfflinePending,
                });
            }
            Err(err) => return Err(err),
        };
        if matches!(push, PushOutcome::RemoteAhead) || pull.remote_changed {
            push = self
                .backend
                .push(sync_folder, Some(&token), &author_name, &author_email)?;
        }
        Ok(Self::report_from_outcomes(pull, push))
    }

    pub fn periodic_sync_step(
        &self,
        config: &SyncConfig,
    ) -> Result<Option<SyncCycleReport>, StorageError> {
        if config.github_username.is_none()
            || config.sync_folder.is_none()
            || !self.has_stored_token()
        {
            return Ok(None);
        }
        self.sync_now(config).map(Some)
    }

    pub fn flush_pending_before_close(&self, config: &SyncConfig) -> Result<bool, StorageError> {
        if config.github_username.is_none() || !self.has_stored_token() {
            return Ok(true);
        }
        let Some(sync_folder) = config.sync_folder.as_deref() else {
            return Ok(true);
        };
        if !self.backend.has_pending(sync_folder)? {
            return Ok(true);
        }
        let report = self.sync_now(config)?;
        Ok(!matches!(report.status, SyncStatus::OfflinePending))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::github_api::{GitHubUser, RepoInfo, RepoSummary};
    use git2::Repository;
    use std::fs;
    use std::sync::Mutex;

    #[derive(Default)]
    struct InMemoryTokenStore {
        token: Mutex<Option<String>>,
    }

    impl TokenStore for InMemoryTokenStore {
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

    struct FakeGitHubClient {
        remote_url: String,
        user_login: String,
        repo_created: bool,
    }

    impl GitHubClient for FakeGitHubClient {
        fn get_authenticated_user(&self, token: &str) -> Result<GitHubUser, StorageError> {
            if token == "bad" {
                return Err(StorageError::Sync("401 Unauthorized".to_owned()));
            }
            Ok(GitHubUser {
                login: self.user_login.clone(),
                name: Some("Alice".to_owned()),
                email: Some("alice@example.com".to_owned()),
            })
        }
        fn list_owner_private_repos(&self, _token: &str) -> Result<Vec<RepoSummary>, StorageError> {
            Ok(vec![RepoSummary {
                name: "folio-notes".to_owned(),
                full_name: format!("{}/folio-notes", self.user_login),
                clone_url: self.remote_url.clone(),
                private: true,
            }])
        }
        fn ensure_private_repo(
            &self,
            _token: &str,
            owner: &str,
            repo_name: &str,
        ) -> Result<RepoInfo, StorageError> {
            Ok(RepoInfo {
                full_name: format!("{owner}/{repo_name}"),
                clone_url: self.remote_url.clone(),
                created: self.repo_created,
            })
        }
    }

    #[test]
    fn connect_with_pat_creates_repo_stores_token_and_disconnect_preserves_files() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let sync_folder = dir.path().join("Notes");
        fs::create_dir_all(&sync_folder).unwrap();
        fs::write(sync_folder.join("local.md"), "# Keep me\n").unwrap();

        let tokens = Arc::new(InMemoryTokenStore::default());
        let github = Arc::new(FakeGitHubClient {
            remote_url: remote_dir.to_str().unwrap().to_owned(),
            user_login: "alice".to_owned(),
            repo_created: true,
        });
        let coordinator = SyncCoordinator::new(github, tokens.clone());

        let (owner, repos) = coordinator.list_private_repos("ghp_secret").unwrap();
        assert_eq!(owner, "alice");
        assert_eq!(repos[0].name, "folio-notes");

        let account = coordinator
            .connect_with_pat("ghp_secret", &sync_folder, "folio-notes")
            .unwrap();
        assert_eq!(account.username, "alice");
        assert_eq!(account.auth_mode, AuthMode::PersonalAccessToken);
        assert_eq!(tokens.get_token().unwrap().as_deref(), Some("ghp_secret"));

        let mut cfg = SyncConfig {
            sync_folder: Some(sync_folder.clone()),
            repo_name: account.repo_name,
            github_username: Some(account.username),
            auth_mode: Some(account.auth_mode),
            ..SyncConfig::default()
        };
        coordinator.disconnect(&mut cfg).unwrap();

        assert_eq!(tokens.get_token().unwrap(), None);
        assert_eq!(cfg.github_username, None);
        assert_eq!(cfg.auth_mode, None);
        assert_eq!(
            fs::read_to_string(sync_folder.join("local.md")).unwrap(),
            "# Keep me\n"
        );
    }

    #[test]
    fn debounced_sync_skips_clean_workspace_and_sync_now_pulls_and_pushes() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let sync_folder = dir.path().join("Notes");
        let tokens = Arc::new(InMemoryTokenStore::default());
        let github = Arc::new(FakeGitHubClient {
            remote_url: remote_dir.to_str().unwrap().to_owned(),
            user_login: "alice".to_owned(),
            repo_created: true,
        });
        let coordinator = SyncCoordinator::new(github, tokens);
        coordinator
            .connect_with_pat("ghp_a", &sync_folder, "folio-notes")
            .unwrap();

        let cfg = SyncConfig {
            sync_folder: Some(sync_folder.clone()),
            repo_name: "folio-notes".to_owned(),
            github_username: Some("alice".to_owned()),
            auth_mode: Some(AuthMode::PersonalAccessToken),
            ..SyncConfig::default()
        };

        assert!(is_path_in_sync_folder(&sync_folder, &sync_folder.join("sub/a.md")));
        assert!(!is_path_in_sync_folder(&sync_folder, &dir.path().join("outside.md")));

        // Clean workspace -> debounced sync skips completely
        assert_eq!(coordinator.sync_debounced_if_dirty(&cfg, false).unwrap(), None);

        // Dirty save -> debounced sync pushes
        fs::write(sync_folder.join("a.md"), "hello\n").unwrap();
        let pushed = coordinator
            .sync_debounced_if_dirty(&cfg, true)
            .unwrap()
            .expect("dirty workspace syncs");
        assert_eq!(
            pushed.push,
            PushOutcome::Pushed {
                commit_created: true
            }
        );
        assert_eq!(pushed.status, SyncStatus::Synced);

        // Second device pushes b.md; sync_now pulls it down
        let dev_b = dir.path().join("dev_b");
        let repo_b = Repository::init(&dev_b).unwrap();
        repo_b.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        crate::storage::git_sync::pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();
        fs::write(dev_b.join("b.md"), "from B\n").unwrap();
        crate::storage::git_sync::commit_and_push(&dev_b, None, "Bob", "bob@example.com").unwrap();

        let report = coordinator.sync_now(&cfg).unwrap();
        assert!(report.pull.remote_changed);
        assert_eq!(fs::read_to_string(sync_folder.join("b.md")).unwrap(), "from B\n");
    }

    #[test]
    fn periodic_sync_retries_while_offline_and_flushes_when_online() {
        assert_eq!(next_sync_interval(&SyncStatus::NotConnected), None);
        assert_eq!(
            next_sync_interval(&SyncStatus::OfflinePending),
            Some(OFFLINE_RETRY_INTERVAL)
        );
        assert_eq!(
            next_sync_interval(&SyncStatus::Synced),
            Some(PERIODIC_SYNC_INTERVAL)
        );

        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let sync_folder = dir.path().join("Notes");
        fs::create_dir_all(&sync_folder).unwrap();

        let tokens = Arc::new(InMemoryTokenStore::default());
        tokens.set_token("ghp_a").unwrap();
        let github = Arc::new(FakeGitHubClient {
            remote_url: remote_dir.to_str().unwrap().to_owned(),
            user_login: "alice".to_owned(),
            repo_created: false,
        });
        let coordinator = SyncCoordinator::new(github, tokens);

        // Disconnected config -> skipped
        let disconnected = SyncConfig::default();
        assert_eq!(
            coordinator.periodic_sync_step(&disconnected).unwrap(),
            None
        );

        // Initialize repo pointing to not-yet-existing remote -> simulates offline
        let repo = Repository::init(&sync_folder).unwrap();
        repo.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        let cfg = SyncConfig {
            sync_folder: Some(sync_folder.clone()),
            repo_name: "folio-notes".to_owned(),
            github_username: Some("alice".to_owned()),
            auth_mode: Some(AuthMode::PersonalAccessToken),
            ..SyncConfig::default()
        };

        fs::write(sync_folder.join("offline.md"), "saved offline\n").unwrap();
        let offline_report = coordinator
            .periodic_sync_step(&cfg)
            .unwrap()
            .expect("connected config runs step");
        assert_eq!(offline_report.status, SyncStatus::OfflinePending);
        assert!(!coordinator.flush_pending_before_close(&cfg).unwrap());

        // Remote becomes reachable -> periodic_sync_step & flush_pending_before_close succeed
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();
        let online_report = coordinator.periodic_sync_step(&cfg).unwrap().unwrap();
        assert_eq!(online_report.status, SyncStatus::Synced);
        assert!(coordinator.flush_pending_before_close(&cfg).unwrap());
    }

    #[test]
    fn sync_coordinator_delegates_to_custom_sync_backend() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct CustomBackend {
            pushes: AtomicUsize,
            pulls: AtomicUsize,
        }
        impl SyncBackend for CustomBackend {
            fn name(&self) -> &'static str {
                "webdav-mock"
            }
            fn link(
                &self,
                _sync_folder: &Path,
                _remote_url: &str,
                _token: Option<&str>,
                _author_name: &str,
                _author_email: &str,
            ) -> Result<PullOutcome, StorageError> {
                Ok(PullOutcome::default())
            }
            fn pull(
                &self,
                _sync_folder: &Path,
                _token: Option<&str>,
                _author_name: &str,
                _author_email: &str,
            ) -> Result<PullOutcome, StorageError> {
                self.pulls.fetch_add(1, Ordering::SeqCst);
                Ok(PullOutcome::default())
            }
            fn push(
                &self,
                _sync_folder: &Path,
                _token: Option<&str>,
                _author_name: &str,
                _author_email: &str,
            ) -> Result<PushOutcome, StorageError> {
                self.pushes.fetch_add(1, Ordering::SeqCst);
                Ok(PushOutcome::Pushed {
                    commit_created: true,
                })
            }
            fn has_pending(&self, _sync_folder: &Path) -> Result<bool, StorageError> {
                Ok(false)
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let tokens = Arc::new(InMemoryTokenStore::default());
        tokens.set_token("tok").unwrap();
        let github = Arc::new(FakeGitHubClient {
            remote_url: "https://example.com".to_owned(),
            user_login: "alice".to_owned(),
            repo_created: false,
        });
        let backend = Arc::new(CustomBackend {
            pushes: AtomicUsize::new(0),
            pulls: AtomicUsize::new(0),
        });
        let coord = SyncCoordinator::with_backend(github, tokens, backend.clone());
        assert_eq!(coord.backend_name(), "webdav-mock");

        let cfg = SyncConfig {
            sync_folder: Some(dir.path().to_path_buf()),
            repo_name: "vault".to_owned(),
            github_username: Some("alice".to_owned()),
            auth_mode: Some(AuthMode::PersonalAccessToken),
            ..SyncConfig::default()
        };
        let report = coord.sync_now(&cfg).unwrap();
        assert_eq!(report.status, SyncStatus::Synced);
        assert_eq!(backend.pushes.load(Ordering::SeqCst), 1);
        assert_eq!(backend.pulls.load(Ordering::SeqCst), 1);
    }
}
