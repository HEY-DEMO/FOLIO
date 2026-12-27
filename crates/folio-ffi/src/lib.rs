uniffi::setup_scaffolding!();

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDate};
use folio_core::core::buffer::{LineEnding, TextBuffer};
use folio_core::core::markdown::{DocumentHighlights, TokenKind, highlight_document};
use folio_core::journal::{
    compose_journal_file, create_daily_journal, discard_empty_journal, format_journal_heading,
    is_disk_journal_empty, is_journal_content_empty, journal_file_path, parse_journal_mood,
    split_journal_content, week_days_for,
};
use folio_core::sidebar::{
    categories_for_note, create_favorite_category, create_folder_in_sync,
    create_regular_note_in_folder, is_favorited_anywhere, scan_sync_folder_contents, search_notes,
    toggle_favorite_in_category,
};
use folio_core::storage::config_store::{
    AuthMode, DEFAULT_FAVORITE_CATEGORY, DEFAULT_SYNC_REPO_NAME, FavoriteCategory, StoredConfig,
    load_config_at, save_config_at,
};
use folio_core::storage::credentials::TokenStore;
use folio_core::storage::error::StorageError;
use folio_core::storage::file_io::{read_note, write_note};
use folio_core::storage::git_sync::is_markdown_path;
use folio_core::storage::github_api::{
    DEFAULT_GITHUB_OAUTH_CLIENT_ID, GitHubClient, UreqGitHubClient,
};
use folio_core::storage::platform::canonical_path_key;
use folio_core::sync::{
    ConnectedAccount, DeviceLoginStep, SyncCoordinator, SyncCycleReport, SyncStatus,
    is_path_in_sync_folder,
};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FolioFfiError {
    #[error("file not found: {path}")]
    NotFound { path: String },
    #[error("file is not valid UTF-8: {path}")]
    InvalidUtf8 { path: String },
    #[error("file was modified on disk: {path}")]
    ModifiedOnDisk { path: String },
    #[error("offline: {detail}")]
    Offline { detail: String },
    #[error("{detail}")]
    Sync { detail: String },
    #[error("{detail}")]
    Io { detail: String },
}

impl From<StorageError> for FolioFfiError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::NotFound(p) => Self::NotFound {
                path: p.display().to_string(),
            },
            StorageError::InvalidUtf8(p) => Self::InvalidUtf8 {
                path: p.display().to_string(),
            },
            StorageError::ModifiedOnDisk(p) => Self::ModifiedOnDisk {
                path: p.display().to_string(),
            },
            StorageError::PermissionDenied(p) => Self::Io {
                detail: format!("permission denied: {}", p.display()),
            },
            StorageError::Git(e) => Self::Sync {
                detail: e.to_string(),
            },
            StorageError::Offline(detail) => Self::Offline { detail },
            StorageError::Sync(detail) => Self::Sync { detail },
            StorageError::Io(e) => Self::Io {
                detail: e.to_string(),
            },
        }
    }
}

#[uniffi::export(callback_interface)]
pub trait FfiTokenStore: Send + Sync {
    fn get_token(&self) -> Result<Option<String>, FolioFfiError>;
    fn set_token(&self, token: String) -> Result<(), FolioFfiError>;
    fn delete_token(&self) -> Result<(), FolioFfiError>;
}

struct BridgeTokenStore {
    inner: Box<dyn FfiTokenStore>,
}

impl TokenStore for BridgeTokenStore {
    fn get_token(&self) -> Result<Option<String>, StorageError> {
        self.inner
            .get_token()
            .map_err(|e| StorageError::Sync(e.to_string()))
    }

    fn set_token(&self, token: &str) -> Result<(), StorageError> {
        self.inner
            .set_token(token.to_owned())
            .map_err(|e| StorageError::Sync(e.to_string()))
    }

    fn delete_token(&self) -> Result<(), StorageError> {
        self.inner
            .delete_token()
            .map_err(|e| StorageError::Sync(e.to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioAuthMode {
    OAuthDeviceFlow,
    PersonalAccessToken,
}

impl From<AuthMode> for FolioAuthMode {
    fn from(mode: AuthMode) -> Self {
        match mode {
            AuthMode::OAuthDeviceFlow => Self::OAuthDeviceFlow,
            AuthMode::PersonalAccessToken => Self::PersonalAccessToken,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioSyncStatus {
    NotConnected,
    Syncing,
    Synced,
    PendingLocal,
    OfflinePending,
    Conflict { count: u32 },
    Error { message: String },
}

impl From<SyncStatus> for FolioSyncStatus {
    fn from(status: SyncStatus) -> Self {
        match status {
            SyncStatus::NotConnected => Self::NotConnected,
            SyncStatus::Syncing => Self::Syncing,
            SyncStatus::Synced => Self::Synced,
            SyncStatus::PendingLocal => Self::PendingLocal,
            SyncStatus::OfflinePending => Self::OfflinePending,
            SyncStatus::Conflict { count } => Self::Conflict {
                count: count as u32,
            },
            SyncStatus::Error(message) => Self::Error { message },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioTokenKind {
    Plain,
    CodeBlock,
    Blockquote,
    Heading,
    Punctuation,
    ListMarker,
    Emphasis,
    Strong,
    LinkUrl,
    LinkLabel,
    InlineCode,
}

impl From<TokenKind> for FolioTokenKind {
    fn from(kind: TokenKind) -> Self {
        match kind {
            TokenKind::Plain => Self::Plain,
            TokenKind::CodeBlock => Self::CodeBlock,
            TokenKind::Blockquote => Self::Blockquote,
            TokenKind::Heading => Self::Heading,
            TokenKind::Punctuation => Self::Punctuation,
            TokenKind::ListMarker => Self::ListMarker,
            TokenKind::Emphasis => Self::Emphasis,
            TokenKind::Strong => Self::Strong,
            TokenKind::LinkUrl => Self::LinkUrl,
            TokenKind::LinkLabel => Self::LinkLabel,
            TokenKind::InlineCode => Self::InlineCode,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioFavoriteCategory {
    pub name: String,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FolioConfig {
    pub dark_mode: bool,
    pub editor_font_size: f32,
    pub editor_line_height: f32,
    pub tab_size: u32,
    pub sync_folder_path: String,
    pub repo_name: String,
    pub github_username: Option<String>,
    pub oauth_client_id: Option<String>,
    pub auth_mode: Option<FolioAuthMode>,
    pub favorite_categories: Vec<FolioFavoriteCategory>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioWeekDay {
    pub iso_date: String,
    pub weekday_short: String,
    pub day_num: u32,
    pub is_today: bool,
    pub has_journal: bool,
    pub mood: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioJournalState {
    pub iso_date: String,
    pub heading: String,
    pub is_today: bool,
    pub exists: bool,
    pub body: String,
    pub mood: Option<u8>,
    pub file_path: String,
    pub mtime_ms: Option<u64>,
    pub is_favorited: bool,
    pub favorited_categories: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioSidebarNote {
    pub path: String,
    pub title: String,
    pub folder: Option<String>,
    pub is_journal: bool,
    pub favorited_categories: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioSidebarSnapshot {
    pub folders: Vec<String>,
    pub notes: Vec<FolioSidebarNote>,
    pub favorite_categories: Vec<FolioFavoriteCategory>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioLoadedNote {
    pub path: String,
    pub title: String,
    pub raw_text: String,
    pub line_ending: String,
    pub mtime_ms: Option<u64>,
    pub in_sync_folder: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioWriteResult {
    pub path: String,
    pub title: String,
    pub mtime_ms: Option<u64>,
    pub in_sync_folder: bool,
    pub is_markdown: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioHighlightSpan {
    pub start_utf16: u32,
    pub end_utf16: u32,
    pub kind: FolioTokenKind,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioTextStats {
    pub line: u32,
    pub col: u32,
    pub words: u32,
    pub chars: u32,
    pub lines_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioDeviceCodePrompt {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in_secs: u64,
    pub interval_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioConnectedAccount {
    pub username: String,
    pub repo_name: String,
    pub sync_folder: String,
    pub auth_mode: FolioAuthMode,
    pub updated_paths: Vec<String>,
    pub conflict_copies: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioDeviceLoginStep {
    Pending,
    SlowDown,
    Expired,
    AccessDenied,
    Connected { account: FolioConnectedAccount },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioSyncReport {
    pub status: FolioSyncStatus,
    pub remote_changed: bool,
    pub updated_paths: Vec<String>,
    pub deleted_paths: Vec<String>,
    pub conflict_copies: Vec<String>,
}

fn system_time_to_ms(t: Option<SystemTime>) -> Option<u64> {
    t.and_then(|st| st.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

fn parse_iso_date(iso_date: &str) -> Result<NaiveDate, FolioFfiError> {
    NaiveDate::parse_from_str(iso_date.trim(), "%Y-%m-%d").map_err(|_| FolioFfiError::Sync {
        detail: format!("invalid ISO date `{iso_date}`"),
    })
}

fn path_to_string(path: &Path) -> String {
    path.display().to_string()
}

fn title_from_path(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled.md")
        .to_owned()
}

fn map_connected_account(acc: ConnectedAccount) -> FolioConnectedAccount {
    FolioConnectedAccount {
        username: acc.username,
        repo_name: acc.repo_name,
        sync_folder: path_to_string(&acc.sync_folder),
        auth_mode: acc.auth_mode.into(),
        updated_paths: acc
            .pull_outcome
            .updated_paths
            .iter()
            .map(|p| path_to_string(p))
            .collect(),
        conflict_copies: acc
            .pull_outcome
            .conflict_copies
            .iter()
            .map(|p| path_to_string(p))
            .collect(),
    }
}

fn map_sync_report(report: SyncCycleReport) -> FolioSyncReport {
    FolioSyncReport {
        status: report.status.into(),
        remote_changed: report.pull.remote_changed,
        updated_paths: report
            .pull
            .updated_paths
            .iter()
            .map(|p| path_to_string(p))
            .collect(),
        deleted_paths: report
            .pull
            .deleted_paths
            .iter()
            .map(|p| path_to_string(p))
            .collect(),
        conflict_copies: report
            .pull
            .conflict_copies
            .iter()
            .map(|p| path_to_string(p))
            .collect(),
    }
}

fn to_ffi_categories(cats: &[FavoriteCategory]) -> Vec<FolioFavoriteCategory> {
    cats.iter()
        .map(|c| FolioFavoriteCategory {
            name: c.name.clone(),
            notes: c.notes.iter().map(|p| path_to_string(p)).collect(),
        })
        .collect()
}

fn compute_utf16_highlights(text: &str) -> Vec<FolioHighlightSpan> {
    let normalized = text.replace("\r\n", "\n");
    let docs: DocumentHighlights = highlight_document(&normalized);
    let mut byte_to_utf16 = vec![0u32; normalized.len() + 1];
    let mut utf16_pos = 0u32;
    for (byte_idx, ch) in normalized.char_indices() {
        byte_to_utf16[byte_idx] = utf16_pos;
        utf16_pos += ch.len_utf16() as u32;
    }
    byte_to_utf16[normalized.len()] = utf16_pos;

    let mut spans = Vec::new();
    let mut line_start_byte = 0usize;
    let line_count = docs.line_count();
    for (row_idx, raw_line) in normalized.split('\n').enumerate() {
        if row_idx < line_count
            && let Some(line_hl) = docs.line(row_idx)
        {
            for seg in &line_hl.segments {
                if seg.kind == TokenKind::Plain {
                    continue;
                }
                let start_b = (line_start_byte + seg.range.start).min(normalized.len());
                let end_b = (line_start_byte + seg.range.end).min(normalized.len());
                if start_b < end_b {
                    spans.push(FolioHighlightSpan {
                        start_utf16: byte_to_utf16[start_b],
                        end_utf16: byte_to_utf16[end_b],
                        kind: seg.kind.into(),
                    });
                }
            }
        }
        line_start_byte += raw_line.len() + 1;
    }
    spans
}

fn compute_stats(text: &str, cursor_utf16: u32) -> FolioTextStats {
    let normalized = text.replace("\r\n", "\n");
    let mut buf = TextBuffer::from_raw(&normalized, LineEnding::Lf);
    let total_utf16 = buf.len_utf16() as u32;
    let clamped_utf16 = cursor_utf16.min(total_utf16) as usize;
    let byte_off = buf.utf16_to_byte(clamped_utf16);
    buf.move_to(byte_off);
    let (line, col) = buf.cursor_line_col();
    FolioTextStats {
        line: line as u32,
        col: col as u32,
        words: buf.word_count() as u32,
        chars: buf.char_count() as u32,
        lines_count: buf.line_count() as u32,
    }
}

#[derive(uniffi::Object)]
pub struct FolioEngine {
    app_data_dir: PathBuf,
    config_lock: Mutex<()>,
    coordinator: SyncCoordinator,
}

#[cfg(target_os = "android")]
static INIT_ANDROID_CERTS: std::sync::Once = std::sync::Once::new();

impl FolioEngine {
    pub fn with_github_client(
        app_data_dir: String,
        token_store: Box<dyn FfiTokenStore>,
        github: Arc<dyn GitHubClient>,
    ) -> Arc<Self> {
        #[cfg(target_os = "android")]
        INIT_ANDROID_CERTS.call_once(|| {
            for candidate in [
                "/apex/com.android.conscrypt/cacerts",
                "/system/etc/security/cacerts",
            ] {
                let p = Path::new(candidate);
                if p.is_dir() && unsafe { git2::opts::set_ssl_cert_dir(p) }.is_ok() {
                    break;
                }
            }
        });
        let dir = PathBuf::from(app_data_dir);
        let _ = std::fs::create_dir_all(&dir);
        let sync_dir = dir.join("sync_repo");
        let _ = std::fs::create_dir_all(&sync_dir);
        Arc::new(Self {
            app_data_dir: dir,
            config_lock: Mutex::new(()),
            coordinator: SyncCoordinator::new(
                github,
                Arc::new(BridgeTokenStore { inner: token_store }),
            ),
        })
    }

    fn config_path(&self) -> PathBuf {
        self.app_data_dir.join("config.toml")
    }

    fn default_sync_folder(&self) -> PathBuf {
        self.app_data_dir.join("sync_repo")
    }

    fn load_stored_config(&self) -> Result<StoredConfig, FolioFfiError> {
        let mut cfg = load_config_at(&self.config_path())?;
        if cfg.sync.sync_folder.is_none() {
            cfg.sync.sync_folder = Some(self.default_sync_folder());
        }
        Ok(cfg)
    }

    fn save_stored_config(&self, cfg: &StoredConfig) -> Result<(), FolioFfiError> {
        save_config_at(&self.config_path(), cfg).map_err(Into::into)
    }

    fn build_journal_state(
        &self,
        date: NaiveDate,
        cfg: &StoredConfig,
        loaded_opt: Option<(String, Option<u8>, Option<u64>, bool)>,
    ) -> FolioJournalState {
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let file_path = journal_file_path(&base, date);
        let is_today = date == Local::now().date_naive();
        let heading = format_journal_heading(date);
        let is_favorited = is_favorited_anywhere(&cfg.favorite_categories, &file_path);
        let favorited_categories = categories_for_note(&cfg.favorite_categories, &file_path);
        let (exists, body, mood, mtime_ms) = match loaded_opt {
            Some((body, mood, mtime_ms, exists)) => (exists, body, mood, mtime_ms),
            None => (false, String::new(), None, None),
        };
        FolioJournalState {
            iso_date: date.format("%Y-%m-%d").to_string(),
            heading,
            is_today,
            exists,
            body,
            mood,
            file_path: path_to_string(&file_path),
            mtime_ms,
            is_favorited,
            favorited_categories,
        }
    }
}

#[uniffi::export]
impl FolioEngine {
    #[uniffi::constructor]
    pub fn new(app_data_dir: String, token_store: Box<dyn FfiTokenStore>) -> Arc<Self> {
        Self::with_github_client(
            app_data_dir,
            token_store,
            Arc::new(UreqGitHubClient::new()),
        )
    }

    pub fn default_oauth_client_id(&self) -> Option<String> {
        DEFAULT_GITHUB_OAUTH_CLIENT_ID.map(ToOwned::to_owned)
    }

    pub fn default_sync_repo_name(&self) -> String {
        DEFAULT_SYNC_REPO_NAME.to_owned()
    }

    pub fn default_favorite_category_name(&self) -> String {
        DEFAULT_FAVORITE_CATEGORY.to_owned()
    }

    pub fn config(&self) -> Result<FolioConfig, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let sync_folder_path = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        Ok(FolioConfig {
            dark_mode: cfg.dark_mode,
            editor_font_size: cfg.editor_font_size,
            editor_line_height: cfg.editor_line_height,
            tab_size: cfg.tab_size as u32,
            sync_folder_path: path_to_string(&sync_folder_path),
            repo_name: cfg.sync.repo_name.clone(),
            github_username: cfg.sync.github_username.clone(),
            oauth_client_id: cfg.sync.oauth_client_id.clone(),
            auth_mode: cfg.sync.auth_mode.map(Into::into),
            favorite_categories: to_ffi_categories(&cfg.favorite_categories),
        })
    }

    pub fn set_dark_mode(&self, dark_mode: bool) -> Result<(), FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        cfg.dark_mode = dark_mode;
        self.save_stored_config(&cfg)
    }

    pub fn today_iso(&self) -> String {
        Local::now().date_naive().format("%Y-%m-%d").to_string()
    }

    pub fn shift_week(&self, iso_date: String, delta_weeks: i32) -> Result<String, FolioFfiError> {
        let date = parse_iso_date(&iso_date)?;
        let shifted = date + chrono::Duration::weeks(i64::from(delta_weeks));
        Ok(shifted.format("%Y-%m-%d").to_string())
    }

    pub fn week_days(&self, anchor_iso: String) -> Result<Vec<FolioWeekDay>, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let anchor = parse_iso_date(&anchor_iso)?;
        let today = Local::now().date_naive();
        let days = week_days_for(anchor, today, &base);
        Ok(days
            .into_iter()
            .map(|d| {
                let path = journal_file_path(&base, d.date);
                let mood = if d.has_journal {
                    std::fs::read_to_string(&path)
                        .ok()
                        .and_then(|raw| parse_journal_mood(&raw))
                } else {
                    None
                };
                FolioWeekDay {
                    iso_date: d.date.format("%Y-%m-%d").to_string(),
                    weekday_short: d.weekday_short.to_owned(),
                    day_num: d.day_num,
                    is_today: d.is_today,
                    has_journal: d.has_journal,
                    mood,
                }
            })
            .collect())
    }

    pub fn load_journal(&self, iso_date: String) -> Result<FolioJournalState, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let date = parse_iso_date(&iso_date)?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let path = journal_file_path(&base, date);
        if path.is_file()
            && let Ok(loaded) = read_note(&path)
            && !is_disk_journal_empty(&loaded.raw_text)
        {
            let (mood, clean_body) = split_journal_content(&loaded.raw_text);
            return Ok(self.build_journal_state(
                date,
                &cfg,
                Some((clean_body, mood, system_time_to_ms(loaded.mtime), true)),
            ));
        }
        Ok(self.build_journal_state(date, &cfg, None))
    }

    pub fn create_daily_journal(&self, iso_date: String) -> Result<FolioJournalState, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let date = parse_iso_date(&iso_date)?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let loaded = create_daily_journal(&base, date)?;
        let (mood, clean_body) = split_journal_content(&loaded.raw_text);
        Ok(self.build_journal_state(
            date,
            &cfg,
            Some((clean_body, mood, system_time_to_ms(loaded.mtime), true)),
        ))
    }

    pub fn save_journal(
        &self,
        iso_date: String,
        body: String,
        mood: Option<u8>,
        _force: bool,
    ) -> Result<FolioJournalState, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let date = parse_iso_date(&iso_date)?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let path = journal_file_path(&base, date);
        let full_text = compose_journal_file(&body, mood);
        let mtime = write_note(&path, &full_text, None, true)?;
        let (parsed_mood, clean_body) = split_journal_content(&full_text);
        Ok(self.build_journal_state(
            date,
            &cfg,
            Some((clean_body, parsed_mood, system_time_to_ms(mtime), true)),
        ))
    }

    pub fn is_journal_empty(
        &self,
        iso_date: String,
        body: String,
        mood: Option<u8>,
    ) -> Result<bool, FolioFfiError> {
        let date = parse_iso_date(&iso_date)?;
        Ok(is_journal_content_empty(date, &body, mood))
    }

    pub fn discard_empty_journal(&self, iso_date: String) -> Result<bool, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let date = parse_iso_date(&iso_date)?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        Ok(discard_empty_journal(&base, date)?)
    }

    pub fn scan_sidebar(&self, query: String) -> Result<FolioSidebarSnapshot, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let scan = scan_sync_folder_contents(&base);
        let filtered = if query.trim().is_empty() {
            scan.notes
        } else {
            search_notes(&scan.notes, &[], &query)
        };
        let notes = filtered
            .into_iter()
            .map(|n| {
                let is_journal = n.folder.as_deref() == Some("journals");
                let favorited_categories = categories_for_note(&cfg.favorite_categories, &n.path);
                FolioSidebarNote {
                    path: path_to_string(&n.path),
                    title: n.title,
                    folder: n.folder,
                    is_journal,
                    favorited_categories,
                }
            })
            .collect();
        Ok(FolioSidebarSnapshot {
            folders: scan.folders,
            notes,
            favorite_categories: to_ffi_categories(&cfg.favorite_categories),
        })
    }

    pub fn create_folder(&self, folder_name: String) -> Result<String, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let created = create_folder_in_sync(&base, &folder_name)?;
        Ok(path_to_string(&created))
    }

    pub fn create_regular_note(
        &self,
        folder_rel: Option<String>,
        note_name: String,
    ) -> Result<FolioLoadedNote, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let target_dir = match folder_rel.as_deref() {
            Some(rel) if !rel.trim().is_empty() => base.join(rel.trim()),
            _ => base.clone(),
        };
        let loaded = create_regular_note_in_folder(&target_dir, &note_name)?;
        Ok(FolioLoadedNote {
            path: path_to_string(&loaded.path),
            title: title_from_path(&loaded.path),
            line_ending: if loaded.raw_text.contains("\r\n") {
                "CRLF".to_owned()
            } else {
                "LF".to_owned()
            },
            raw_text: loaded.raw_text,
            mtime_ms: system_time_to_ms(loaded.mtime),
            in_sync_folder: is_path_in_sync_folder(&base, &loaded.path),
        })
    }

    pub fn create_favorite_category(&self, name: String) -> Result<(), FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        if create_favorite_category(&mut cfg.favorite_categories, &name) {
            self.save_stored_config(&cfg)?;
        }
        Ok(())
    }

    pub fn toggle_favorite(
        &self,
        category: Option<String>,
        note_path: String,
    ) -> Result<bool, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        let added = toggle_favorite_in_category(
            &mut cfg.favorite_categories,
            category.as_deref(),
            Path::new(&note_path),
        );
        self.save_stored_config(&cfg)?;
        Ok(added)
    }

    pub fn read_note(&self, path: String) -> Result<FolioLoadedNote, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let loaded = read_note(Path::new(&path))?;
        Ok(FolioLoadedNote {
            path: path_to_string(&loaded.path),
            title: title_from_path(&loaded.path),
            line_ending: if loaded.raw_text.contains("\r\n") {
                "CRLF".to_owned()
            } else {
                "LF".to_owned()
            },
            raw_text: loaded.raw_text,
            mtime_ms: system_time_to_ms(loaded.mtime),
            in_sync_folder: is_path_in_sync_folder(&base, &loaded.path),
        })
    }

    pub fn write_note(
        &self,
        path: String,
        contents: String,
        expected_mtime_ms: Option<u64>,
        force: bool,
    ) -> Result<FolioWriteResult, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let target = PathBuf::from(&path);
        if !force
            && let Some(expected_ms) = expected_mtime_ms
            && let Ok(meta) = std::fs::metadata(&target)
            && let Some(current_ms) = system_time_to_ms(meta.modified().ok())
            && current_ms != expected_ms
        {
            return Err(FolioFfiError::ModifiedOnDisk {
                path: path_to_string(&target),
            });
        }
        let mtime = write_note(&target, &contents, None, true)?;
        let canon = canonical_path_key(&target);
        Ok(FolioWriteResult {
            path: path_to_string(&canon),
            title: title_from_path(&canon),
            mtime_ms: system_time_to_ms(mtime),
            in_sync_folder: is_path_in_sync_folder(&base, &canon),
            is_markdown: is_markdown_path(&canon),
        })
    }

    pub fn highlight_markdown(&self, text: String) -> Vec<FolioHighlightSpan> {
        compute_utf16_highlights(&text)
    }

    pub fn text_stats(&self, text: String, cursor_utf16: u32) -> FolioTextStats {
        compute_stats(&text, cursor_utf16)
    }

    pub fn has_stored_token(&self) -> bool {
        self.coordinator.has_stored_token()
    }

    pub fn initial_sync_status(&self) -> Result<FolioSyncStatus, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        if cfg.sync.github_username.is_some()
            && cfg.sync.sync_folder.is_some()
            && self.coordinator.has_stored_token()
        {
            Ok(FolioSyncStatus::Syncing)
        } else {
            Ok(FolioSyncStatus::NotConnected)
        }
    }

    pub fn connect_with_pat(
        &self,
        pat: String,
        repo_name: String,
    ) -> Result<FolioConnectedAccount, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let repo = if repo_name.trim().is_empty() {
            DEFAULT_SYNC_REPO_NAME
        } else {
            repo_name.trim()
        };
        let account = self.coordinator.connect_with_pat(&pat, &base, repo)?;
        cfg.sync.github_username = Some(account.username.clone());
        cfg.sync.repo_name = account.repo_name.clone();
        cfg.sync.sync_folder = Some(account.sync_folder.clone());
        cfg.sync.auth_mode = Some(account.auth_mode);
        self.save_stored_config(&cfg)?;
        Ok(map_connected_account(account))
    }

    pub fn start_device_login(
        &self,
        client_id: String,
    ) -> Result<FolioDeviceCodePrompt, FolioFfiError> {
        let effective = if client_id.trim().is_empty() {
            DEFAULT_GITHUB_OAUTH_CLIENT_ID.unwrap_or("").to_owned()
        } else {
            client_id
        };
        let prompt = self.coordinator.start_device_login(&effective)?;
        Ok(FolioDeviceCodePrompt {
            device_code: prompt.device_code,
            user_code: prompt.user_code,
            verification_uri: prompt.verification_uri,
            expires_in_secs: prompt.expires_in_secs,
            interval_secs: prompt.interval_secs,
        })
    }

    pub fn poll_and_connect_device_login(
        &self,
        client_id: String,
        device_code: String,
        repo_name: String,
    ) -> Result<FolioDeviceLoginStep, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        let base = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let effective = if client_id.trim().is_empty() {
            DEFAULT_GITHUB_OAUTH_CLIENT_ID.unwrap_or("").to_owned()
        } else {
            client_id
        };
        let repo = if repo_name.trim().is_empty() {
            DEFAULT_SYNC_REPO_NAME
        } else {
            repo_name.trim()
        };
        let step = self
            .coordinator
            .poll_and_connect_device_login(&effective, &device_code, &base, repo)?;
        match step {
            DeviceLoginStep::Pending => Ok(FolioDeviceLoginStep::Pending),
            DeviceLoginStep::SlowDown => Ok(FolioDeviceLoginStep::SlowDown),
            DeviceLoginStep::Expired => Ok(FolioDeviceLoginStep::Expired),
            DeviceLoginStep::AccessDenied => Ok(FolioDeviceLoginStep::AccessDenied),
            DeviceLoginStep::Connected(acc) => {
                cfg.sync.github_username = Some(acc.username.clone());
                cfg.sync.repo_name = acc.repo_name.clone();
                cfg.sync.sync_folder = Some(acc.sync_folder.clone());
                cfg.sync.auth_mode = Some(acc.auth_mode);
                if !effective.trim().is_empty() {
                    cfg.sync.oauth_client_id = Some(effective.trim().to_owned());
                }
                self.save_stored_config(&cfg)?;
                Ok(FolioDeviceLoginStep::Connected {
                    account: map_connected_account(acc),
                })
            }
        }
    }

    pub fn disconnect(&self) -> Result<(), FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        self.coordinator.disconnect(&mut cfg.sync)?;
        self.save_stored_config(&cfg)
    }

    pub fn launch_pull(&self) -> Result<FolioSyncReport, FolioFfiError> {
        let sync_cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?.sync
        };
        let report = self.coordinator.launch_pull(&sync_cfg)?;
        Ok(map_sync_report(report))
    }

    pub fn sync_now(&self) -> Result<FolioSyncReport, FolioFfiError> {
        let sync_cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?.sync
        };
        let report = self.coordinator.sync_now(&sync_cfg)?;
        Ok(map_sync_report(report))
    }

    pub fn sync_debounced_if_dirty(
        &self,
        pending_local: bool,
    ) -> Result<Option<FolioSyncReport>, FolioFfiError> {
        let sync_cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?.sync
        };
        let report = self
            .coordinator
            .sync_debounced_if_dirty(&sync_cfg, pending_local)?;
        Ok(report.map(map_sync_report))
    }

    pub fn periodic_sync_step(&self) -> Result<Option<FolioSyncReport>, FolioFfiError> {
        let sync_cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?.sync
        };
        let report = self.coordinator.periodic_sync_step(&sync_cfg)?;
        Ok(report.map(map_sync_report))
    }

    pub fn flush_pending_before_close(&self) -> Result<bool, FolioFfiError> {
        let sync_cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?.sync
        };
        Ok(self.coordinator.flush_pending_before_close(&sync_cfg)?)
    }

    pub fn is_path_in_sync_folder(&self, path: String) -> Result<bool, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        Ok(is_path_in_sync_folder(&base, Path::new(&path)))
    }
}

#[allow(dead_code)]
fn _keep_duration_used(_d: Duration) {}

#[cfg(test)]
mod tests {
    use super::*;
    use folio_core::storage::github_api::{DeviceCodePrompt, DeviceTokenPoll, GitHubUser, RepoInfo};
    use git2::Repository;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryFfiTokens {
        token: Mutex<Option<String>>,
    }

    impl FfiTokenStore for MemoryFfiTokens {
        fn get_token(&self) -> Result<Option<String>, FolioFfiError> {
            Ok(self.token.lock().unwrap().clone())
        }
        fn set_token(&self, token: String) -> Result<(), FolioFfiError> {
            *self.token.lock().unwrap() = Some(token);
            Ok(())
        }
        fn delete_token(&self) -> Result<(), FolioFfiError> {
            *self.token.lock().unwrap() = None;
            Ok(())
        }
    }

    struct FakeGh {
        remote_url: String,
    }

    impl GitHubClient for FakeGh {
        fn start_device_flow(&self, _client_id: &str) -> Result<DeviceCodePrompt, StorageError> {
            Ok(DeviceCodePrompt {
                device_code: "d".to_owned(),
                user_code: "U-123".to_owned(),
                verification_uri: "https://github.com/login/device".to_owned(),
                expires_in_secs: 600,
                interval_secs: 5,
            })
        }
        fn poll_device_token(
            &self,
            _client_id: &str,
            _device_code: &str,
        ) -> Result<DeviceTokenPoll, StorageError> {
            Ok(DeviceTokenPoll::AccessToken("tok".to_owned()))
        }
        fn get_authenticated_user(&self, _token: &str) -> Result<GitHubUser, StorageError> {
            Ok(GitHubUser {
                login: "alice".to_owned(),
                name: Some("Alice".to_owned()),
                email: Some("alice@example.com".to_owned()),
            })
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
                created: true,
            })
        }
    }

    #[test]
    fn ffi_journal_sidebar_and_highlight_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let today = engine.today_iso();
        let initial = engine.load_journal(today.clone()).unwrap();
        assert!(!initial.exists);

        let created = engine.create_daily_journal(today.clone()).unwrap();
        assert!(created.exists);
        assert!(
            engine
                .is_journal_empty(today.clone(), created.body.clone(), created.mood)
                .unwrap()
        );

        let saved = engine
            .save_journal(today.clone(), "# Hello\nMy day".to_owned(), Some(4), true)
            .unwrap();
        assert_eq!(saved.mood, Some(4));

        let days = engine.week_days(today.clone()).unwrap();
        assert_eq!(days.len(), 7);
        assert_eq!(days.iter().find(|d| d.iso_date == today).unwrap().mood, Some(4));

        engine.create_favorite_category("Work".to_owned()).unwrap();
        assert!(
            engine
                .toggle_favorite(Some("Work".to_owned()), saved.file_path.clone())
                .unwrap()
        );

        engine.create_folder("projects".to_owned()).unwrap();
        let note = engine
            .create_regular_note(Some("projects".to_owned()), "roadmap".to_owned())
            .unwrap();
        assert!(note.in_sync_folder);

        let snap = engine.scan_sidebar("roadmap".to_owned()).unwrap();
        assert_eq!(snap.notes.len(), 1);
        assert_eq!(snap.notes[0].folder.as_deref(), Some("projects"));

        // Verify UTF-16 highlight indices account for 2-UTF16-unit emoji cleanly
        let md = "🦀 `code`".to_owned();
        let spans = engine.highlight_markdown(md.clone());
        let inline_span = spans
            .iter()
            .find(|s| s.kind == FolioTokenKind::InlineCode)
            .expect("inline code span present");
        let utf16_units: Vec<u16> = md.encode_utf16().collect();
        let slice = String::from_utf16(
            &utf16_units[inline_span.start_utf16 as usize..inline_span.end_utf16 as usize],
        )
        .unwrap();
        assert_eq!(slice, "`code`");

        let stats = engine.text_stats(md, 9);
        assert_eq!(stats.line, 1);
        assert_eq!(stats.words, 2);
    }

    #[test]
    fn ffi_sync_connect_and_push_with_callback_token_store() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let app_dir = dir.path().join("app_data");
        let tokens = Box::new(MemoryFfiTokens::default());
        let gh = Arc::new(FakeGh {
            remote_url: remote_dir.to_str().unwrap().to_owned(),
        });
        let engine = FolioEngine::with_github_client(app_dir.display().to_string(), tokens, gh);

        let acc = engine
            .connect_with_pat("ghp_123".to_owned(), "folio-notes".to_owned())
            .unwrap();
        assert_eq!(acc.username, "alice");
        assert!(engine.has_stored_token());

        let today = engine.today_iso();
        engine
            .save_journal(today, "Synced entry".to_owned(), Some(5), true)
            .unwrap();
        let report = engine.sync_now().unwrap();
        assert_eq!(report.status, FolioSyncStatus::Synced);
    }
}
