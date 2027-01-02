uniffi::setup_scaffolding!();

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDate};
use folio_core::analytics::compute_mood_insights;
use folio_core::core::buffer::{LineEnding, TextBuffer};
use folio_core::core::markdown::{
    ActiveTypingStyle, CalloutKind, DocumentHighlights, DocBlock, ImageAlign, ImageResizeHandle,
    ImageWrap, InlineStyle, InlineStylePatch, TableAlign, TokenKind,
    apply_inline_style as core_apply_inline_style,
    apply_text_edit_preserving_meta as core_apply_text_edit_preserving_meta,
    clear_inline_style as core_clear_inline_style,
    compute_memory_resize as core_compute_memory_resize, extract_fenced_code_blocks,
    extract_markdown_tables, highlight_document, insert_image_at,
    insert_styled_text as core_insert_styled_text, parse_rich_blocks,
    remove_image_anchor as core_remove_image_anchor, serialize_image_tag, split_folio_meta,
    toggle_checklist_at_offset, update_image_attrs_with_height, visible_byte_range_after_edit,
};
use folio_core::export::{
    export_note_html as core_export_note_html,
    export_note_markdown as core_export_note_markdown,
    export_notes_zip as core_export_notes_zip,
};
use folio_core::storage::assets::{
    MemoryImageSource, delete_unreferenced_assets_for_markdowns,
    migrate_note_assets_to_sync_folder, resolve_markdown_asset_path, save_memory_image,
    scan_memory_gallery,
};
use folio_core::history::{
    DiffLineKind, HISTORY_RETENTION_DAYS, diff_revisions, list_revisions,
    purge_all_expired_history, read_revision, record_revision, restore_revision,
};
use folio_core::index::{
    NoteListFilter, NoteListScope, NoteSortOrder, WorkspaceIndex,
};
use folio_core::journal::{
    compose_journal_preserving_metadata, create_daily_journal, discard_empty_journal,
    format_journal_heading, is_disk_journal_empty, is_journal_content_empty, journal_file_path,
    parse_journal_mood, split_journal_content, week_days_for,
};
use folio_core::links::resolve_wikilink_target;
use folio_core::metadata::{
    NoteColor, NoteMetadataPatch, apply_note_metadata_patch, split_note_metadata,
};
use folio_core::reminders::{
    ReminderRepeat, collect_reminders, snooze_reminder_timestamp,
};
use folio_core::security::{
    clear_app_pin, is_note_locked as core_is_note_locked,
    lock_note_markdown as core_lock_note_markdown, set_app_pin,
    unlock_note_markdown as core_unlock_note_markdown, verify_app_pin,
};
use folio_core::sidebar::{
    categories_for_note, create_favorite_category, create_folder_in_sync,
    create_regular_note_in_folder, is_favorited_anywhere, scan_sync_folder_contents, search_notes,
    toggle_favorite_in_category,
};
use folio_core::storage::config_store::{
    AuthMode, DEFAULT_FAVORITE_CATEGORY, DEFAULT_SYNC_REPO_NAME, DailyJournalReminderConfig,
    FavoriteCategory, StoredConfig, load_config_at, save_config_at,
};
use folio_core::storage::credentials::TokenStore;
use folio_core::storage::error::StorageError;
use folio_core::storage::file_io::{read_note, write_note};
use folio_core::storage::git_sync::is_markdown_path;
use folio_core::storage::github_api::{GitHubClient, UreqGitHubClient};
use folio_core::storage::platform::canonical_path_key;
use folio_core::sync::{
    ConnectedAccount, SyncCoordinator, SyncCycleReport, SyncStatus, is_path_in_sync_folder,
};
use folio_core::trash::{
    DEFAULT_TRASH_RETENTION_DAYS, TrashKind, delete_forever as core_delete_forever,
    empty_trash as core_empty_trash, list_trash as core_list_trash,
    move_to_trash as core_move_to_trash, purge_expired_trash as core_purge_expired_trash,
    restore_from_trash as core_restore_from_trash,
};
use folio_core::updates::{
    UpdateError, UpdateInfo, UpdatePlatform, check_for_update as core_check_for_update,
    download_update as core_download_update,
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
    #[error("update error: {detail}")]
    Update { detail: String },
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

impl From<UpdateError> for FolioFfiError {
    fn from(err: UpdateError) -> Self {
        Self::Update {
            detail: err.to_string(),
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
    PersonalAccessToken,
}

impl From<AuthMode> for FolioAuthMode {
    fn from(mode: AuthMode) -> Self {
        match mode {
            AuthMode::OAuthDeviceFlow | AuthMode::PersonalAccessToken => Self::PersonalAccessToken,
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
    pub editor_font_family: String,
    pub editor_font_size: f32,
    pub editor_line_height: f32,
    pub editor_text_color: Option<String>,
    pub editor_accent_color: Option<String>,
    pub default_highlight_color: Option<String>,
    pub tab_size: u32,
    pub sync_folder_path: String,
    pub repo_name: String,
    pub github_username: Option<String>,
    pub auth_mode: Option<FolioAuthMode>,
    pub favorite_categories: Vec<FolioFavoriteCategory>,
    pub check_updates_on_startup: bool,
    pub startup_prompt_answered: bool,
    pub launch_on_startup: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioUpdateInfo {
    pub version: String,
    pub tag: String,
    pub asset_name: String,
    pub asset_url: String,
    pub checksum_url: Option<String>,
}

impl From<UpdateInfo> for FolioUpdateInfo {
    fn from(info: UpdateInfo) -> Self {
        Self {
            version: info.version,
            tag: info.tag,
            asset_name: info.asset_name,
            asset_url: info.asset_url,
            checksum_url: info.checksum_url,
        }
    }
}

impl From<FolioUpdateInfo> for UpdateInfo {
    fn from(info: FolioUpdateInfo) -> Self {
        Self {
            version: info.version,
            tag: info.tag,
            asset_name: info.asset_name,
            asset_url: info.asset_url,
            checksum_url: info.checksum_url,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioDownloadedUpdate {
    pub path: String,
    pub version: String,
    pub asset_name: String,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioBlockKind {
    Text,
    Image,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioImageAlign {
    Left,
    Center,
    Full,
}

impl From<ImageAlign> for FolioImageAlign {
    fn from(align: ImageAlign) -> Self {
        match align {
            ImageAlign::Left => Self::Left,
            ImageAlign::Center => Self::Center,
            ImageAlign::Full => Self::Full,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioImageWrap {
    Break,
    Square,
}

impl From<ImageWrap> for FolioImageWrap {
    fn from(wrap: ImageWrap) -> Self {
        match wrap {
            ImageWrap::Break => Self::Break,
            ImageWrap::Square => Self::Square,
        }
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FolioInlineStyle {
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<String>,
    pub background_color: Option<String>,
}

fn to_ffi_inline_style(style: &InlineStyle) -> FolioInlineStyle {
    FolioInlineStyle {
        font_family: style.font_family.clone(),
        font_size: style.font_size,
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        color: style.color.clone(),
        background_color: style.background_color.clone(),
    }
}

fn from_ffi_inline_style(style: &FolioInlineStyle) -> InlineStyle {
    InlineStyle {
        font_family: style.font_family.clone(),
        font_size: style.font_size,
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        color: style.color.clone(),
        background_color: style.background_color.clone(),
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FolioInlineStylePatch {
    pub font_family: Option<String>,
    pub font_family_clear: bool,
    pub font_size: Option<f32>,
    pub font_size_clear: bool,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub color: Option<String>,
    pub color_clear: bool,
    pub background_color: Option<String>,
    pub background_color_clear: bool,
}

fn from_ffi_style_patch(patch: &FolioInlineStylePatch) -> InlineStylePatch {
    InlineStylePatch {
        font_family: if patch.font_family_clear {
            Some(None)
        } else {
            patch.font_family.clone().map(Some)
        },
        font_size: if patch.font_size_clear {
            Some(None)
        } else {
            patch.font_size.map(Some)
        },
        bold: patch.bold,
        italic: patch.italic,
        underline: patch.underline,
        color: if patch.color_clear {
            Some(None)
        } else {
            patch.color.clone().map(Some)
        },
        background_color: if patch.background_color_clear {
            Some(None)
        } else {
            patch.background_color.clone().map(Some)
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioTextEdit {
    pub text: String,
    pub start_utf16: u32,
    pub end_utf16: u32,
    pub cursor_utf16: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioSavedMemoryAsset {
    pub disk_path: String,
    pub markdown_src: String,
    pub alt: String,
    pub width: u32,
    pub height: u32,
    pub resized: bool,
}

fn from_ffi_image_align(align: FolioImageAlign) -> ImageAlign {
    match align {
        FolioImageAlign::Left => ImageAlign::Left,
        FolioImageAlign::Center => ImageAlign::Center,
        FolioImageAlign::Full => ImageAlign::Full,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioImageResizeHandle {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

fn from_ffi_resize_handle(handle: FolioImageResizeHandle) -> ImageResizeHandle {
    match handle {
        FolioImageResizeHandle::Top => ImageResizeHandle::Top,
        FolioImageResizeHandle::Bottom => ImageResizeHandle::Bottom,
        FolioImageResizeHandle::Left => ImageResizeHandle::Left,
        FolioImageResizeHandle::Right => ImageResizeHandle::Right,
        FolioImageResizeHandle::TopLeft => ImageResizeHandle::TopLeft,
        FolioImageResizeHandle::TopRight => ImageResizeHandle::TopRight,
        FolioImageResizeHandle::BottomLeft => ImageResizeHandle::BottomLeft,
        FolioImageResizeHandle::BottomRight => ImageResizeHandle::BottomRight,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioImageDimensions {
    pub width: u32,
    pub height: Option<u32>,
}

fn from_ffi_image_wrap(wrap: FolioImageWrap) -> ImageWrap {
    match wrap {
        FolioImageWrap::Break => ImageWrap::Break,
        FolioImageWrap::Square => ImageWrap::Square,
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FolioRichRun {
    pub text: String,
    pub kind: FolioTokenKind,
    pub style: FolioInlineStyle,
    pub bold: bool,
    pub italic: bool,
    pub is_heading: bool,
    pub raw_start_utf16: u32,
    pub raw_end_utf16: u32,
    pub outer_start_utf16: u32,
    pub outer_end_utf16: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioCalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl From<CalloutKind> for FolioCalloutKind {
    fn from(k: CalloutKind) -> Self {
        match k {
            CalloutKind::Note => Self::Note,
            CalloutKind::Tip => Self::Tip,
            CalloutKind::Important => Self::Important,
            CalloutKind::Warning => Self::Warning,
            CalloutKind::Caution => Self::Caution,
        }
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FolioRichLine {
    pub raw_line_index: u32,
    pub raw_start_utf16: u32,
    pub raw_end_utf16: u32,
    pub raw_text: String,
    pub runs: Vec<FolioRichRun>,
    pub is_heading: bool,
    pub heading_level: u8,
    pub is_blockquote: bool,
    pub is_code_block: bool,
    pub checklist_checked: Option<bool>,
    pub callout_kind: Option<FolioCalloutKind>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FolioRichBlock {
    pub kind: FolioBlockKind,
    pub start_utf16: u32,
    pub end_utf16: u32,
    pub lines: Vec<FolioRichLine>,
    pub src: Option<String>,
    pub alt: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub align: Option<FolioImageAlign>,
    pub x_percent: u8,
    pub wrap: Option<FolioImageWrap>,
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

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioRepoDiscovery {
    pub owner: String,
    pub repo_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioSyncReport {
    pub status: FolioSyncStatus,
    pub remote_changed: bool,
    pub updated_paths: Vec<String>,
    pub deleted_paths: Vec<String>,
    pub conflict_copies: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioNoteColor {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Gray,
}

impl From<NoteColor> for FolioNoteColor {
    fn from(c: NoteColor) -> Self {
        match c {
            NoteColor::Red => Self::Red,
            NoteColor::Orange => Self::Orange,
            NoteColor::Yellow => Self::Yellow,
            NoteColor::Green => Self::Green,
            NoteColor::Blue => Self::Blue,
            NoteColor::Purple => Self::Purple,
            NoteColor::Pink => Self::Pink,
            NoteColor::Gray => Self::Gray,
        }
    }
}

fn from_ffi_note_color(c: FolioNoteColor) -> NoteColor {
    match c {
        FolioNoteColor::Red => NoteColor::Red,
        FolioNoteColor::Orange => NoteColor::Orange,
        FolioNoteColor::Yellow => NoteColor::Yellow,
        FolioNoteColor::Green => NoteColor::Green,
        FolioNoteColor::Blue => NoteColor::Blue,
        FolioNoteColor::Purple => NoteColor::Purple,
        FolioNoteColor::Pink => NoteColor::Pink,
        FolioNoteColor::Gray => NoteColor::Gray,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioNoteMetadata {
    pub mood: Option<u8>,
    pub pinned: bool,
    pub archived: bool,
    pub locked: bool,
    pub color: Option<FolioNoteColor>,
    pub tags: Vec<String>,
    pub weather: Option<String>,
    pub location: Option<String>,
    pub reminder: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct FolioNoteMetadataPatch {
    pub mood: Option<u8>,
    pub mood_clear: bool,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
    pub locked: Option<bool>,
    pub color: Option<FolioNoteColor>,
    pub color_clear: bool,
    pub add_tag: Option<String>,
    pub remove_tag: Option<String>,
    pub weather: Option<String>,
    pub weather_clear: bool,
    pub location: Option<String>,
    pub location_clear: bool,
    pub reminder: Option<String>,
    pub reminder_clear: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioTagCount {
    pub tag: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioColorCount {
    pub color: FolioNoteColor,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioWorkspaceFacets {
    pub tags: Vec<FolioTagCount>,
    pub colors: Vec<FolioColorCount>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioNoteListScope {
    AllNotes,
    Journals,
    Favorites,
    Archive,
    Tag { tag: String },
    Color { color: FolioNoteColor },
    Folder { relative_path: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioNoteSortOrder {
    UpdatedDesc,
    CreatedDesc,
    TitleAsc,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioNoteListFilter {
    pub scope: FolioNoteListScope,
    pub search_query: String,
    pub sort: FolioNoteSortOrder,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioNoteCard {
    pub path: String,
    pub relative_path: String,
    pub folder: Option<String>,
    pub title: String,
    pub snippet: String,
    pub is_journal: bool,
    pub journal_date: Option<String>,
    pub mood: Option<u8>,
    pub is_favorited: bool,
    pub has_memory_images: bool,
    pub pinned: bool,
    pub archived: bool,
    pub locked: bool,
    pub color: Option<FolioNoteColor>,
    pub tags: Vec<String>,
    pub weather: Option<String>,
    pub location: Option<String>,
    pub reminder: Option<String>,
    pub word_count: u32,
    pub created_ms: u64,
    pub updated_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioHeatmapDay {
    pub date: String,
    pub day_of_month: u32,
    pub has_journal: bool,
    pub note_count: u32,
    pub mood: Option<u8>,
    pub activity_level: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioMonthHeatmap {
    pub year: i32,
    pub month: u32,
    pub first_weekday_sun0: u8,
    pub days: Vec<FolioHeatmapDay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioTrashKind {
    Note,
    Folder,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioTrashItem {
    pub id: String,
    pub kind: FolioTrashKind,
    pub original_rel_path: String,
    pub title: String,
    pub deleted_at_epoch_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioHistoryRevision {
    pub rev_id: String,
    pub created_at_epoch_secs: u64,
    pub byte_len: u32,
    pub summary: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioDiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioDiffLine {
    pub kind: FolioDiffLineKind,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioDiffHunk {
    pub old_start: u32,
    pub new_start: u32,
    pub lines: Vec<FolioDiffLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioWikiLink {
    pub raw: String,
    pub target: String,
    pub alias: Option<String>,
    pub resolved_path: Option<String>,
    pub resolved_rel_path: Option<String>,
    pub resolved_title: Option<String>,
    pub line_number: u32,
    pub snippet: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioBacklink {
    pub source_path: String,
    pub source_rel_path: String,
    pub source_title: String,
    pub line_number: u32,
    pub snippet: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioNoteRelations {
    pub outbound: Vec<FolioWikiLink>,
    pub backlinks: Vec<FolioBacklink>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioMoodScoreCount {
    pub score: u8,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioMoodTrendPoint {
    pub date: String,
    pub mood: u8,
    pub weather: Option<String>,
    pub note_rel_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioWeatherMoodSummary {
    pub weather: String,
    pub entry_count: u32,
    pub average_mood_x100: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioMoodInsights {
    pub total_rated_entries: u32,
    pub average_mood_x100: u32,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub distribution: Vec<FolioMoodScoreCount>,
    pub trend: Vec<FolioMoodTrendPoint>,
    pub weather_breakdown: Vec<FolioWeatherMoodSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioMemoryGalleryItem {
    pub image_path: String,
    pub markdown_src: String,
    pub alt: String,
    pub parent_path: Option<String>,
    pub parent_rel_path: Option<String>,
    pub parent_title: Option<String>,
    pub is_journal: bool,
    pub journal_date: Option<String>,
    pub modified_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioReminderRepeat {
    Once,
    DailyHabit,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioReminderItem {
    pub id: String,
    pub title: String,
    pub target_path: Option<String>,
    pub target_rel_path: Option<String>,
    pub journal_date: Option<String>,
    pub due_at_iso: String,
    pub repeat: FolioReminderRepeat,
    pub is_due: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioDailyReminderConfig {
    pub enabled: bool,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioFencedCodeBlock {
    pub start_utf16: u32,
    pub end_utf16: u32,
    pub language: Option<String>,
    pub code_text: String,
    pub start_line: u32,
    pub end_line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FolioTableAlign {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioTableRow {
    pub cells: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioTableBlock {
    pub start_utf16: u32,
    pub end_utf16: u32,
    pub headers: Vec<String>,
    pub alignments: Vec<FolioTableAlign>,
    pub rows: Vec<FolioTableRow>,
    pub start_line: u32,
    pub end_line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioLiveEnhancements {
    pub code_blocks: Vec<FolioFencedCodeBlock>,
    pub tables: Vec<FolioTableBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioExportStats {
    pub notes_exported: u32,
    pub assets_bundled: u32,
    pub bytes_written: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FolioAppLockStatus {
    pub enabled: bool,
    pub has_pin: bool,
    pub idle_lock_minutes: u32,
    pub allow_biometric: bool,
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

fn map_config(cfg: &StoredConfig, sync_folder_path: &Path) -> FolioConfig {
    FolioConfig {
        dark_mode: cfg.dark_mode,
        editor_font_family: cfg.editor_font_family.clone(),
        editor_font_size: cfg.editor_font_size,
        editor_line_height: cfg.editor_line_height,
        editor_text_color: cfg.editor_text_color.clone(),
        editor_accent_color: cfg.editor_accent_color.clone(),
        default_highlight_color: cfg.default_highlight_color.clone(),
        tab_size: cfg.tab_size as u32,
        sync_folder_path: path_to_string(sync_folder_path),
        repo_name: cfg.sync.repo_name.clone(),
        github_username: cfg.sync.github_username.clone(),
        auth_mode: cfg.sync.auth_mode.map(Into::into),
        favorite_categories: to_ffi_categories(&cfg.favorite_categories),
        check_updates_on_startup: cfg.check_updates_on_startup,
        startup_prompt_answered: cfg.startup_prompt_answered,
        launch_on_startup: cfg.launch_on_startup,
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

fn byte_to_utf16_offsets(text: &str) -> Vec<u32> {
    let mut map = vec![0u32; text.len() + 1];
    let mut utf16_pos = 0u32;
    for (byte_idx, ch) in text.char_indices() {
        map[byte_idx] = utf16_pos;
        utf16_pos += ch.len_utf16() as u32;
    }
    map[text.len()] = utf16_pos;
    map
}

fn utf16_to_byte_offset(text: &str, target_utf16: u32) -> usize {
    let mut units = 0u32;
    for (byte_idx, ch) in text.char_indices() {
        if units >= target_utf16 {
            return byte_idx;
        }
        let next = units + ch.len_utf16() as u32;
        if target_utf16 < next {
            return byte_idx;
        }
        units = next;
    }
    text.len()
}

fn selection_after_edit(old: &str, old_start: usize, old_end: usize, new: &str) -> (u32, u32, u32) {
    let range = visible_byte_range_after_edit(old, old_start..old_end, new);
    let new_utf16 = byte_to_utf16_offsets(new);
    let start_u16 = new_utf16[range.start.min(new.len())];
    let end_u16 = new_utf16[range.end.min(new.len())];
    (start_u16, end_u16, end_u16)
}

fn ffi_rich_document(text: &str) -> Vec<FolioRichBlock> {
    let utf16 = byte_to_utf16_offsets(text);
    let u16_at = |byte: usize| utf16[byte.min(text.len())];
    parse_rich_blocks(text)
        .into_iter()
        .map(|block| match block {
            DocBlock::Text { raw_range, lines } => FolioRichBlock {
                kind: FolioBlockKind::Text,
                start_utf16: u16_at(raw_range.start),
                end_utf16: u16_at(raw_range.end),
                lines: lines
                    .into_iter()
                    .map(|line| FolioRichLine {
                        raw_line_index: line.raw_line_index as u32,
                        raw_start_utf16: u16_at(line.raw_range.start),
                        raw_end_utf16: u16_at(line.raw_range.end),
                        raw_text: line.raw_text,
                        runs: line
                            .runs
                            .into_iter()
                            .map(|run| FolioRichRun {
                                text: run.visible_text,
                                kind: run.kind.into(),
                                style: to_ffi_inline_style(&run.style),
                                bold: run.bold,
                                italic: run.italic,
                                is_heading: run.is_heading,
                                raw_start_utf16: u16_at(run.raw_range.start),
                                raw_end_utf16: u16_at(run.raw_range.end),
                                outer_start_utf16: u16_at(run.outer_raw_range.start),
                                outer_end_utf16: u16_at(run.outer_raw_range.end),
                            })
                            .collect(),
                        is_heading: line.is_heading,
                        heading_level: line.heading_level,
                        is_blockquote: line.is_blockquote,
                        is_code_block: line.is_code_block,
                        checklist_checked: line.checklist_checked,
                        callout_kind: line.callout_kind.map(Into::into),
                    })
                    .collect(),
                src: None,
                alt: None,
                width: None,
                height: None,
                align: None,
                x_percent: 50,
                wrap: None,
            },
            DocBlock::Image {
                raw_range,
                src,
                alt,
                width,
                height,
                align,
                x_percent,
                wrap,
            } => FolioRichBlock {
                kind: FolioBlockKind::Image,
                start_utf16: u16_at(raw_range.start),
                end_utf16: u16_at(raw_range.end),
                lines: Vec::new(),
                src: Some(src),
                alt: Some(alt),
                width,
                height,
                align: Some(align.into()),
                x_percent,
                wrap: Some(wrap.into()),
            },
        })
        .collect()
}

fn compute_stats(text: &str, cursor_utf16: u32) -> FolioTextStats {
    let normalized = text.replace("\r\n", "\n");
    let (body, _) = split_folio_meta(&normalized);
    let mut buf = TextBuffer::from_raw(body, LineEnding::Lf);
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

#[cfg(any(target_os = "android", test))]
fn der_to_pem_block(der: &[u8]) -> Option<String> {
    if der.len() < 4 || der.first() != Some(&0x30) {
        return None;
    }
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, der);
    let mut out = String::with_capacity(b64.len() + 64);
    out.push_str("-----BEGIN CERTIFICATE-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        if let Ok(line) = std::str::from_utf8(chunk) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("-----END CERTIFICATE-----");
    Some(out)
}

#[cfg(any(target_os = "android", test))]
fn write_mozilla_roots_pem(out_file: &Path) -> Result<usize, String> {
    let mut pem = String::new();
    let mut count = 0usize;
    for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
        if let Some(block) = der_to_pem_block(cert.as_ref()) {
            pem.push_str(&block);
            pem.push('\n');
            count += 1;
        }
    }
    if count == 0 {
        return Err("no Mozilla root certificates available".to_owned());
    }
    if let Some(parent) = out_file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(out_file, pem.as_bytes()).map_err(|e| e.to_string())?;
    Ok(count)
}

#[cfg(any(target_os = "android", test))]
fn extract_pem_certificates(raw: &str) -> Vec<String> {
    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let mut certs = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find(BEGIN) {
        let after_start = &rest[start..];
        let Some(end_rel) = after_start.find(END) else {
            break;
        };
        let end = end_rel + END.len();
        certs.push(after_start[..end].trim().to_owned());
        rest = &after_start[end..];
    }
    certs
}

#[cfg(any(target_os = "android", test))]
fn build_ca_bundle_from_dirs(dirs: &[&Path], out_file: &Path) -> Option<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    let mut pem = String::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let lossy = String::from_utf8_lossy(&bytes);
            let blocks = extract_pem_certificates(&lossy);
            if blocks.is_empty() {
                if let Some(block) = der_to_pem_block(&bytes)
                    && seen.insert(block.clone())
                {
                    pem.push_str(&block);
                    pem.push('\n');
                }
            } else {
                for block in blocks {
                    if seen.insert(block.clone()) {
                        pem.push_str(&block);
                        pem.push('\n');
                    }
                }
            }
        }
    }
    if pem.is_empty() {
        return None;
    }
    if let Some(parent) = out_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(out_file, pem.as_bytes()).ok()?;
    Some(out_file.to_path_buf())
}

#[cfg(any(target_os = "android", test))]
fn resolve_android_ssl_cert_file(app_data_dir: &Path, system_dirs: &[&Path]) -> Option<PathBuf> {
    let preferred = app_data_dir.join("ca-certificates.pem");
    if let Ok(meta) = std::fs::metadata(&preferred)
        && meta.is_file()
        && meta.len() > 0
    {
        return Some(preferred);
    }
    build_ca_bundle_from_dirs(system_dirs, &preferred)
}

#[cfg(target_os = "android")]
fn configure_android_ssl_certs(app_data_dir: &Path) {
    let mozilla_pem = app_data_dir.join("mozilla-roots.pem");
    let mozilla_status = match write_mozilla_roots_pem(&mozilla_pem) {
        Ok(count) => match unsafe { git2::opts::set_ssl_cert_file(&mozilla_pem) } {
            Ok(()) => format!("mozilla_roots={count}(ok)"),
            Err(err) => format!("mozilla_roots={count}(load_err: {err})"),
        },
        Err(err) => format!("mozilla_roots=err({err})"),
    };

    let system_dirs = [
        Path::new("/apex/com.android.conscrypt/cacerts"),
        Path::new("/system/etc/security/cacerts"),
    ];
    let mut device_status = None;
    if let Some(cert_file) = resolve_android_ssl_cert_file(app_data_dir, &system_dirs) {
        let dev_count = std::fs::read_to_string(&cert_file)
            .map(|s| s.matches("-----BEGIN CERTIFICATE-----").count())
            .unwrap_or(0);
        match unsafe { git2::opts::set_ssl_cert_file(&cert_file) } {
            Ok(()) => {
                device_status = Some(format!("device_cas={dev_count}(ok)"));
            }
            Err(err) => {
                device_status = Some(format!("device_cas={dev_count}(load_err: {err})"));
            }
        }
    }
    if !matches!(device_status.as_deref(), Some(s) if s.ends_with("(ok)")) {
        for dir in system_dirs {
            let has_files = std::fs::read_dir(dir)
                .ok()
                .is_some_and(|mut it| it.next().is_some());
            if has_files && unsafe { git2::opts::set_ssl_cert_dir(dir) }.is_ok() {
                device_status = Some(format!("device_cas=dir({})", dir.display()));
                break;
            }
        }
    }

    let summary = format!(
        "{mozilla_status}, {}",
        device_status.unwrap_or_else(|| "device_cas=none".to_owned())
    );
    folio_core::storage::git_sync::set_ssl_diagnostics(summary);
}

impl FolioEngine {
    pub fn with_github_client(
        app_data_dir: String,
        token_store: Box<dyn FfiTokenStore>,
        github: Arc<dyn GitHubClient>,
    ) -> Arc<Self> {
        let dir = PathBuf::from(app_data_dir);
        let _ = std::fs::create_dir_all(&dir);
        #[cfg(target_os = "android")]
        INIT_ANDROID_CERTS.call_once(|| configure_android_ssl_certs(&dir));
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
        Ok(map_config(&cfg, &sync_folder_path))
    }

    pub fn set_dark_mode(&self, dark_mode: bool) -> Result<(), FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        cfg.dark_mode = dark_mode;
        self.save_stored_config(&cfg)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_editor_defaults(
        &self,
        font_family: Option<String>,
        font_size: Option<f32>,
        text_color: Option<String>,
        clear_text_color: bool,
        accent_color: Option<String>,
        clear_accent_color: bool,
        default_highlight_color: Option<String>,
        clear_default_highlight_color: bool,
    ) -> Result<FolioConfig, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        if let Some(font) = font_family {
            let trimmed = font.trim();
            if !trimmed.is_empty() {
                cfg.editor_font_family = trimmed.to_owned();
            }
        }
        if let Some(size) = font_size {
            cfg.editor_font_size = size.clamp(10.0, 48.0);
            cfg.editor_line_height = (cfg.editor_font_size * 1.55).round().max(20.0);
        }
        if clear_text_color {
            cfg.editor_text_color = None;
        } else if let Some(color) = text_color {
            cfg.editor_text_color = Some(color);
        }
        if clear_accent_color {
            cfg.editor_accent_color = None;
        } else if let Some(color) = accent_color {
            cfg.editor_accent_color = Some(color);
        }
        if clear_default_highlight_color {
            cfg.default_highlight_color = None;
        } else if let Some(color) = default_highlight_color {
            cfg.default_highlight_color = Some(color);
        }
        self.save_stored_config(&cfg)?;
        let sync_folder_path = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        Ok(map_config(&cfg, &sync_folder_path))
    }

    pub fn set_update_preferences(
        &self,
        check_updates_on_startup: Option<bool>,
        startup_prompt_answered: Option<bool>,
        launch_on_startup: Option<bool>,
    ) -> Result<FolioConfig, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        if let Some(value) = check_updates_on_startup {
            cfg.check_updates_on_startup = value;
        }
        if let Some(value) = startup_prompt_answered {
            cfg.startup_prompt_answered = value;
        }
        if let Some(value) = launch_on_startup {
            cfg.launch_on_startup = value;
        }
        self.save_stored_config(&cfg)?;
        let sync_folder_path = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        Ok(map_config(&cfg, &sync_folder_path))
    }

    pub fn check_for_update(
        &self,
        current_version: String,
    ) -> Result<Option<FolioUpdateInfo>, FolioFfiError> {
        let platform = if cfg!(target_os = "android") {
            UpdatePlatform::Android
        } else {
            UpdatePlatform::Windows
        };
        let info = core_check_for_update(&current_version, platform)?;
        Ok(info.map(Into::into))
    }

    pub fn download_update(
        &self,
        info: FolioUpdateInfo,
        dest_dir: String,
    ) -> Result<FolioDownloadedUpdate, FolioFfiError> {
        let core_info: UpdateInfo = info.into();
        let downloaded = core_download_update(&core_info, Path::new(&dest_dir))?;
        Ok(FolioDownloadedUpdate {
            path: path_to_string(&downloaded.path),
            version: downloaded.version,
            asset_name: downloaded.asset_name,
        })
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
        let existing = std::fs::read_to_string(&path).ok();
        let full_text = compose_journal_preserving_metadata(existing.as_deref(), &body, mood);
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
        let migrated = migrate_note_assets_to_sync_folder(
            &contents,
            &target,
            &base,
            &self.app_data_dir,
        )?;
        let mtime = write_note(&target, &migrated.markdown, None, true)?;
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

    pub fn rich_document(&self, text: String) -> Vec<FolioRichBlock> {
        ffi_rich_document(&text)
    }

    pub fn apply_inline_style(
        &self,
        text: String,
        start_utf16: u32,
        end_utf16: u32,
        patch: FolioInlineStylePatch,
    ) -> FolioTextEdit {
        let start_b = utf16_to_byte_offset(&text, start_utf16);
        let end_b = utf16_to_byte_offset(&text, end_utf16).max(start_b);
        let core_patch = from_ffi_style_patch(&patch);
        let updated = core_apply_inline_style(&text, start_b..end_b, &core_patch);
        let (new_start, new_end, cursor) = selection_after_edit(&text, start_b, end_b, &updated);
        FolioTextEdit {
            text: updated,
            start_utf16: new_start,
            end_utf16: new_end,
            cursor_utf16: cursor,
        }
    }

    pub fn clear_inline_style(&self, text: String, start_utf16: u32, end_utf16: u32) -> FolioTextEdit {
        let start_b = utf16_to_byte_offset(&text, start_utf16);
        let end_b = utf16_to_byte_offset(&text, end_utf16).max(start_b);
        let updated = core_clear_inline_style(&text, start_b..end_b);
        let (new_start, new_end, cursor) = selection_after_edit(&text, start_b, end_b, &updated);
        FolioTextEdit {
            text: updated,
            start_utf16: new_start,
            end_utf16: new_end,
            cursor_utf16: cursor,
        }
    }

    pub fn insert_styled_text(
        &self,
        text: String,
        start_utf16: u32,
        end_utf16: u32,
        typed: String,
        style: FolioInlineStyle,
    ) -> FolioTextEdit {
        let start_b = utf16_to_byte_offset(&text, start_utf16);
        let end_b = utf16_to_byte_offset(&text, end_utf16).max(start_b);
        let core_style = from_ffi_inline_style(&style);
        let (updated, cursor_range) =
            core_insert_styled_text(&text, start_b..end_b, &typed, &core_style);
        let cursor_utf16 = byte_to_utf16_offsets(&updated)[cursor_range.end.min(updated.len())];
        FolioTextEdit {
            text: updated,
            start_utf16: cursor_utf16,
            end_utf16: cursor_utf16,
            cursor_utf16,
        }
    }

    pub fn apply_text_edit_preserving_meta(
        &self,
        text: String,
        start_utf16: u32,
        end_utf16: u32,
        inserted: String,
        style: Option<FolioInlineStyle>,
    ) -> FolioTextEdit {
        let start_b = utf16_to_byte_offset(&text, start_utf16);
        let end_b = utf16_to_byte_offset(&text, end_utf16).max(start_b);
        let core_style = style.as_ref().map(from_ffi_inline_style);
        let (updated, cursor_b) = core_apply_text_edit_preserving_meta(
            &text,
            start_b..end_b,
            &inserted,
            core_style.as_ref(),
        );
        let cursor_utf16 = byte_to_utf16_offsets(&updated)[cursor_b.min(updated.len())];
        FolioTextEdit {
            text: updated,
            start_utf16: cursor_utf16,
            end_utf16: cursor_utf16,
            cursor_utf16,
        }
    }

    pub fn remove_image_anchor(
        &self,
        text: String,
        start_utf16: u32,
        end_utf16: u32,
    ) -> FolioTextEdit {
        let start_b = utf16_to_byte_offset(&text, start_utf16);
        let end_b = utf16_to_byte_offset(&text, end_utf16).max(start_b);
        let (updated, cursor_b) = core_remove_image_anchor(&text, start_b..end_b);
        let cursor_utf16 = byte_to_utf16_offsets(&updated)[cursor_b.min(updated.len())];
        FolioTextEdit {
            text: updated,
            start_utf16: cursor_utf16,
            end_utf16: cursor_utf16,
            cursor_utf16,
        }
    }

    pub fn active_typing_style_at(&self, text: String, cursor_utf16: u32) -> FolioInlineStyle {
        let offset_b = utf16_to_byte_offset(&text, cursor_utf16);
        let active = ActiveTypingStyle::at_offset(&text, offset_b);
        to_ffi_inline_style(&active.style)
    }

    pub fn serialize_image_tag(
        &self,
        src: String,
        alt: String,
        width: Option<u32>,
        align: FolioImageAlign,
        x_percent: u8,
        wrap: FolioImageWrap,
    ) -> String {
        serialize_image_tag(
            &src,
            &alt,
            width,
            from_ffi_image_align(align),
            x_percent,
            from_ffi_image_wrap(wrap),
        )
    }

    pub fn insert_image_at(
        &self,
        text: String,
        target_utf16: u32,
        image_markup: String,
    ) -> FolioTextEdit {
        let target_b = utf16_to_byte_offset(&text, target_utf16);
        let (updated, range) = insert_image_at(&text, target_b, &image_markup);
        let utf16 = byte_to_utf16_offsets(&updated);
        let start = utf16[range.start.min(updated.len())];
        let end = utf16[range.end.min(updated.len())];
        FolioTextEdit {
            text: updated,
            start_utf16: start,
            end_utf16: end,
            cursor_utf16: end,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_image_attrs(
        &self,
        text: String,
        start_utf16: u32,
        end_utf16: u32,
        width: Option<u32>,
        height: Option<u32>,
        align: FolioImageAlign,
        x_percent: u8,
        wrap: FolioImageWrap,
    ) -> FolioTextEdit {
        let start_b = utf16_to_byte_offset(&text, start_utf16);
        let end_b = utf16_to_byte_offset(&text, end_utf16).max(start_b);
        let (updated, new_range) = update_image_attrs_with_height(
            &text,
            start_b..end_b,
            width,
            height,
            from_ffi_image_align(align),
            x_percent,
            from_ffi_image_wrap(wrap),
        );
        let utf16 = byte_to_utf16_offsets(&updated);
        let start = utf16[new_range.start.min(updated.len())];
        let end = utf16[new_range.end.min(updated.len())];
        FolioTextEdit {
            text: updated,
            start_utf16: start,
            end_utf16: end,
            cursor_utf16: end,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compute_memory_resize(
        &self,
        handle: FolioImageResizeHandle,
        start_width: f32,
        start_height: f32,
        start_has_custom_height: bool,
        dx: f32,
        dy: f32,
        max_width: f32,
    ) -> FolioImageDimensions {
        let (width, height) = core_compute_memory_resize(
            from_ffi_resize_handle(handle),
            start_width,
            start_height,
            start_has_custom_height,
            dx,
            dy,
            max_width,
        );
        FolioImageDimensions { width, height }
    }

    pub fn save_memory_image_bytes(
        &self,
        bytes: Vec<u8>,
        stem_hint: String,
        note_path: Option<String>,
    ) -> Result<FolioSavedMemoryAsset, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        let sync_folder = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let note = note_path.as_deref().map(Path::new);
        let saved = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: &stem_hint,
            },
            note,
            Some(&sync_folder),
            &self.app_data_dir,
        )?;
        Ok(FolioSavedMemoryAsset {
            disk_path: path_to_string(&saved.disk_path),
            markdown_src: saved.markdown_src,
            alt: saved.alt,
            width: saved.width,
            height: saved.height,
            resized: saved.resized,
        })
    }

    pub fn resolve_asset_path(&self, src: String, note_path: Option<String>) -> Option<String> {
        let _guard = self.config_lock.lock().ok()?;
        let cfg = self.load_stored_config().ok()?;
        let sync_folder = cfg
            .sync
            .sync_folder
            .clone()
            .unwrap_or_else(|| self.default_sync_folder());
        let note = note_path.as_deref().map(Path::new);
        resolve_markdown_asset_path(&src, note, Some(&sync_folder), &self.app_data_dir)
            .map(|p| path_to_string(&p))
    }

    pub fn cleanup_discarded_note_assets(
        &self,
        raw_text: String,
        note_path: Option<String>,
    ) -> Result<u32, FolioFfiError> {
        let base = self.current_sync_folder()?;
        let path_opt = note_path.map(PathBuf::from);
        let mut removed = delete_unreferenced_assets_for_markdowns(
            &base,
            &[(raw_text.clone(), path_opt.clone())],
        );
        if path_opt.is_none() {
            removed += delete_unreferenced_assets_for_markdowns(
                &self.app_data_dir,
                &[(raw_text, None)],
            );
        }
        Ok(removed as u32)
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

    pub fn list_private_repos(&self, pat: String) -> Result<FolioRepoDiscovery, FolioFfiError> {
        let (owner, repos) = self.coordinator.list_private_repos(&pat)?;
        Ok(FolioRepoDiscovery {
            owner,
            repo_names: repos.into_iter().map(|r| r.name).collect(),
        })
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

    pub fn query_note_list(
        &self,
        filter: FolioNoteListFilter,
    ) -> Result<Vec<FolioNoteCard>, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        let _ = index.save_cache(&self.app_data_dir.join("index.json"));
        let core_filter = NoteListFilter {
            scope: match filter.scope {
                FolioNoteListScope::AllNotes => NoteListScope::AllNotes,
                FolioNoteListScope::Journals => NoteListScope::Journals,
                FolioNoteListScope::Favorites => NoteListScope::Favorites,
                FolioNoteListScope::Archive => NoteListScope::Archive,
                FolioNoteListScope::Tag { tag } => NoteListScope::Tag(tag),
                FolioNoteListScope::Color { color } => {
                    NoteListScope::Color(from_ffi_note_color(color))
                }
                FolioNoteListScope::Folder { relative_path } => {
                    NoteListScope::Folder(relative_path)
                }
            },
            search_query: filter.search_query,
            sort: match filter.sort {
                FolioNoteSortOrder::UpdatedDesc => NoteSortOrder::UpdatedDesc,
                FolioNoteSortOrder::CreatedDesc => NoteSortOrder::CreatedDesc,
                FolioNoteSortOrder::TitleAsc => NoteSortOrder::TitleAsc,
            },
        };
        Ok(index
            .query(&core_filter)
            .into_iter()
            .map(|c| FolioNoteCard {
                path: path_to_string(&c.path),
                relative_path: c.relative_path,
                folder: c.folder,
                title: c.title,
                snippet: c.snippet,
                is_journal: c.is_journal,
                journal_date: c.journal_date,
                mood: c.mood,
                is_favorited: c.is_favorited,
                has_memory_images: c.has_memory_images,
                pinned: c.pinned,
                archived: c.archived,
                locked: c.locked,
                color: c.color.map(Into::into),
                tags: c.tags,
                weather: c.weather,
                location: c.location,
                reminder: c.reminder,
                word_count: c.word_count as u32,
                created_ms: c.created_ms,
                updated_ms: c.updated_ms,
            })
            .collect())
    }

    pub fn monthly_heatmap(&self, year: i32, month: u32) -> Result<FolioMonthHeatmap, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        let hm = index.monthly_heatmap(year, month);
        Ok(FolioMonthHeatmap {
            year: hm.year,
            month: hm.month,
            first_weekday_sun0: hm.first_weekday_sun0,
            days: hm
                .days
                .into_iter()
                .map(|d| FolioHeatmapDay {
                    date: d.date,
                    day_of_month: d.day_of_month,
                    has_journal: d.has_journal,
                    note_count: d.note_count as u32,
                    mood: d.mood,
                    activity_level: d.activity_level,
                })
                .collect(),
        })
    }

    pub fn note_metadata(&self, text: String) -> FolioNoteMetadata {
        let (meta, _) = split_note_metadata(&text);
        FolioNoteMetadata {
            mood: meta.mood,
            pinned: meta.pinned,
            archived: meta.archived,
            locked: meta.locked,
            color: meta.color.map(Into::into),
            tags: meta.tags,
            weather: meta.weather,
            location: meta.location,
            reminder: meta.reminder,
        }
    }

    pub fn apply_metadata_to_text(&self, text: String, patch: FolioNoteMetadataPatch) -> String {
        let core_patch = NoteMetadataPatch {
            mood: if patch.mood_clear {
                Some(None)
            } else {
                patch.mood.map(Some)
            },
            pinned: patch.pinned,
            archived: patch.archived,
            locked: patch.locked,
            color: if patch.color_clear {
                Some(None)
            } else {
                patch.color.map(|c| Some(from_ffi_note_color(c)))
            },
            tags: None,
            add_tag: patch.add_tag,
            remove_tag: patch.remove_tag,
            weather: if patch.weather_clear {
                Some(None)
            } else {
                patch.weather.map(Some)
            },
            location: if patch.location_clear {
                Some(None)
            } else {
                patch.location.map(Some)
            },
            reminder: if patch.reminder_clear {
                Some(None)
            } else {
                patch.reminder.map(Some)
            },
        };
        apply_note_metadata_patch(&text, &core_patch)
    }

    pub fn update_note_metadata_at_path(
        &self,
        path: String,
        patch: FolioNoteMetadataPatch,
    ) -> Result<FolioNoteMetadata, FolioFfiError> {
        let target = PathBuf::from(&path);
        let raw = if target.is_file() {
            read_note(&target)?.raw_text
        } else {
            String::new()
        };
        let updated = self.apply_metadata_to_text(raw, patch);
        write_note(&target, &updated, None, true)?;
        Ok(self.note_metadata(updated))
    }

    pub fn workspace_facets(&self) -> Result<FolioWorkspaceFacets, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        Ok(FolioWorkspaceFacets {
            tags: index
                .all_tags()
                .into_iter()
                .map(|(tag, count)| FolioTagCount {
                    tag,
                    count: count as u32,
                })
                .collect(),
            colors: index
                .all_colors()
                .into_iter()
                .map(|(color, count)| FolioColorCount {
                    color: color.into(),
                    count: count as u32,
                })
                .collect(),
        })
    }

    pub fn move_to_trash(&self, path: String) -> Result<FolioTrashItem, FolioFfiError> {
        let (base, rel) = self.resolve_sync_rel_path(&path)?;
        let now = epoch_secs_now();
        let item = core_move_to_trash(&base, &rel, now)?;
        Ok(map_trash_item(item))
    }

    pub fn list_trash(&self) -> Result<Vec<FolioTrashItem>, FolioFfiError> {
        let base = self.current_sync_folder()?;
        Ok(core_list_trash(&base)?
            .into_iter()
            .map(map_trash_item)
            .collect())
    }

    pub fn restore_from_trash(&self, trash_id: String) -> Result<String, FolioFfiError> {
        let base = self.current_sync_folder()?;
        let restored = core_restore_from_trash(&base, &trash_id)?;
        Ok(path_to_string(&canonical_path_key(&restored)))
    }

    pub fn delete_forever(&self, trash_id: String) -> Result<(), FolioFfiError> {
        let base = self.current_sync_folder()?;
        core_delete_forever(&base, &trash_id)?;
        Ok(())
    }

    pub fn empty_trash(&self) -> Result<u32, FolioFfiError> {
        let base = self.current_sync_folder()?;
        Ok(core_empty_trash(&base)? as u32)
    }

    pub fn purge_expired_trash(&self) -> Result<u32, FolioFfiError> {
        let base = self.current_sync_folder()?;
        Ok(core_purge_expired_trash(&base, epoch_secs_now(), DEFAULT_TRASH_RETENTION_DAYS)? as u32)
    }

    pub fn record_note_history(
        &self,
        path: String,
        content: String,
    ) -> Result<Option<FolioHistoryRevision>, FolioFfiError> {
        let (base, rel) = self.resolve_sync_rel_path(&path)?;
        let rev = record_revision(&base, &rel, &content, epoch_secs_now())?;
        Ok(rev.map(map_history_rev))
    }

    pub fn list_note_history(&self, path: String) -> Result<Vec<FolioHistoryRevision>, FolioFfiError> {
        let (base, rel) = self.resolve_sync_rel_path(&path)?;
        Ok(list_revisions(&base, &rel)?
            .into_iter()
            .map(map_history_rev)
            .collect())
    }

    pub fn purge_expired_history(&self) -> Result<u32, FolioFfiError> {
        let base = self.current_sync_folder()?;
        Ok(purge_all_expired_history(&base, epoch_secs_now(), HISTORY_RETENTION_DAYS)? as u32)
    }

    pub fn diff_note_revision(
        &self,
        path: String,
        rev_id: String,
        current_text: String,
    ) -> Result<Vec<FolioDiffHunk>, FolioFfiError> {
        let (base, rel) = self.resolve_sync_rel_path(&path)?;
        let old_text = read_revision(&base, &rel, &rev_id)?;
        let hunks = diff_revisions(&old_text, &current_text);
        Ok(hunks
            .into_iter()
            .map(|h| FolioDiffHunk {
                old_start: h.old_start as u32,
                new_start: h.new_start as u32,
                lines: h
                    .lines
                    .into_iter()
                    .map(|l| FolioDiffLine {
                        kind: match l.kind {
                            DiffLineKind::Context => FolioDiffLineKind::Context,
                            DiffLineKind::Added => FolioDiffLineKind::Added,
                            DiffLineKind::Removed => FolioDiffLineKind::Removed,
                        },
                        old_line: l.old_line.map(|n| n as u32),
                        new_line: l.new_line.map(|n| n as u32),
                        text: l.text,
                    })
                    .collect(),
            })
            .collect())
    }

    pub fn restore_note_revision(
        &self,
        path: String,
        rev_id: String,
    ) -> Result<String, FolioFfiError> {
        let (base, rel) = self.resolve_sync_rel_path(&path)?;
        Ok(restore_revision(&base, &rel, &rev_id)?)
    }

    pub fn note_links_and_backlinks(
        &self,
        path: String,
    ) -> Result<FolioNoteRelations, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let (_base, rel) = self.resolve_sync_rel_path(&path)?;
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        let outbound = index
            .outbound_links(&rel)
            .into_iter()
            .map(|item| FolioWikiLink {
                raw: item.link.raw,
                target: item.link.target,
                alias: item.link.alias,
                resolved_path: item
                    .resolved_rel_path
                    .as_ref()
                    .map(|rp| path_to_string(&canonical_path_key(&base.join(rp)))),
                resolved_rel_path: item.resolved_rel_path,
                resolved_title: item.resolved_title,
                line_number: item.link.line_number as u32,
                snippet: item.link.snippet,
            })
            .collect();
        let backlinks = index
            .backlinks_for(&rel)
            .into_iter()
            .map(|hit| FolioBacklink {
                source_path: path_to_string(&canonical_path_key(&base.join(&hit.source_rel_path))),
                source_rel_path: hit.source_rel_path,
                source_title: hit.source_title,
                line_number: hit.line_number as u32,
                snippet: hit.snippet,
            })
            .collect();
        Ok(FolioNoteRelations {
            outbound,
            backlinks,
        })
    }

    pub fn resolve_wikilink_path(&self, target: String) -> Result<Option<String>, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        Ok(resolve_wikilink_target(&index, &target)
            .map(|rp| path_to_string(&canonical_path_key(&base.join(rp)))))
    }

    pub fn mood_insights(&self, window_days: Option<u32>) -> Result<FolioMoodInsights, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        let today = Local::now().date_naive();
        let report = compute_mood_insights(&index, today, window_days);
        Ok(FolioMoodInsights {
            total_rated_entries: report.total_rated_entries as u32,
            average_mood_x100: report.average_mood_x100,
            current_streak_days: report.current_streak_days,
            longest_streak_days: report.longest_streak_days,
            distribution: report
                .distribution
                .into_iter()
                .map(|d| FolioMoodScoreCount {
                    score: d.score,
                    count: d.count as u32,
                })
                .collect(),
            trend: report
                .trend
                .into_iter()
                .map(|t| FolioMoodTrendPoint {
                    date: t.date,
                    mood: t.mood,
                    weather: t.weather,
                    note_rel_path: t.note_rel_path,
                })
                .collect(),
            weather_breakdown: report
                .weather_breakdown
                .into_iter()
                .map(|w| FolioWeatherMoodSummary {
                    weather: w.weather,
                    entry_count: w.entry_count as u32,
                    average_mood_x100: w.average_mood_x100,
                })
                .collect(),
        })
    }

    pub fn scan_memory_gallery(&self) -> Result<Vec<FolioMemoryGalleryItem>, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        Ok(scan_memory_gallery(&base, &index)
            .into_iter()
            .map(|m| FolioMemoryGalleryItem {
                image_path: path_to_string(&m.image_path),
                markdown_src: m.markdown_src,
                alt: m.alt,
                parent_path: m.parent_path.map(|p| path_to_string(&p)),
                parent_rel_path: m.parent_rel_path,
                parent_title: m.parent_title,
                is_journal: m.is_journal,
                journal_date: m.journal_date,
                modified_ms: m.modified_ms,
            })
            .collect())
    }

    pub fn list_reminders(&self) -> Result<Vec<FolioReminderItem>, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        let base = cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder());
        let index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        let now_local = Local::now().naive_local();
        Ok(collect_reminders(&index, &cfg.daily_reminder, now_local)
            .into_iter()
            .map(|r| FolioReminderItem {
                id: r.id,
                title: r.title,
                target_path: r
                    .target_rel_path
                    .as_ref()
                    .map(|rp| path_to_string(&canonical_path_key(&base.join(rp)))),
                target_rel_path: r.target_rel_path,
                journal_date: r.journal_date,
                due_at_iso: r.due_at_iso,
                repeat: match r.repeat {
                    ReminderRepeat::Once => FolioReminderRepeat::Once,
                    ReminderRepeat::DailyHabit => FolioReminderRepeat::DailyHabit,
                },
                is_due: r.is_due,
            })
            .collect())
    }

    pub fn snooze_note_reminder(&self, path: String, minutes: u32) -> Result<String, FolioFfiError> {
        let next_ts = snooze_reminder_timestamp(Local::now().naive_local(), i64::from(minutes));
        let target = PathBuf::from(&path);
        let raw = if target.is_file() {
            read_note(&target)?.raw_text
        } else {
            return Err(FolioFfiError::NotFound { path });
        };
        let updated = apply_note_metadata_patch(
            &raw,
            &NoteMetadataPatch {
                reminder: Some(Some(next_ts.clone())),
                ..Default::default()
            },
        );
        write_note(&target, &updated, None, true)?;
        Ok(next_ts)
    }

    pub fn daily_journal_reminder(&self) -> Result<FolioDailyReminderConfig, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        Ok(FolioDailyReminderConfig {
            enabled: cfg.daily_reminder.enabled,
            hour: cfg.daily_reminder.hour,
            minute: cfg.daily_reminder.minute,
        })
    }

    pub fn set_daily_journal_reminder(
        &self,
        enabled: bool,
        hour: u8,
        minute: u8,
    ) -> Result<FolioDailyReminderConfig, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        cfg.daily_reminder = DailyJournalReminderConfig {
            enabled,
            hour: hour.min(23),
            minute: minute.min(59),
        };
        self.save_stored_config(&cfg)?;
        Ok(FolioDailyReminderConfig {
            enabled: cfg.daily_reminder.enabled,
            hour: cfg.daily_reminder.hour,
            minute: cfg.daily_reminder.minute,
        })
    }

    pub fn toggle_checklist(
        &self,
        text: String,
        utf16_offset: u32,
    ) -> Result<FolioTextEdit, FolioFfiError> {
        let byte_off = utf16_to_byte_offset(&text, utf16_offset);
        let (updated, changed) =
            toggle_checklist_at_offset(&text, byte_off).ok_or_else(|| FolioFfiError::Sync {
                detail: "no checklist on target line".to_owned(),
            })?;
        let utf16 = byte_to_utf16_offsets(&updated);
        let start_u16 = utf16[changed.start.min(updated.len())];
        let end_u16 = utf16[changed.end.min(updated.len())];
        Ok(FolioTextEdit {
            text: updated,
            start_utf16: start_u16,
            end_utf16: end_u16,
            cursor_utf16: end_u16,
        })
    }

    pub fn live_enhancements(&self, text: String) -> FolioLiveEnhancements {
        let utf16 = byte_to_utf16_offsets(&text);
        let u16_at = |b: usize| utf16[b.min(text.len())];
        let code_blocks = extract_fenced_code_blocks(&text)
            .into_iter()
            .map(|cb| FolioFencedCodeBlock {
                start_utf16: u16_at(cb.raw_range.start),
                end_utf16: u16_at(cb.raw_range.end),
                language: cb.language,
                code_text: cb.code_text,
                start_line: cb.start_line as u32,
                end_line: cb.end_line as u32,
            })
            .collect();
        let tables = extract_markdown_tables(&text)
            .into_iter()
            .map(|t| FolioTableBlock {
                start_utf16: u16_at(t.raw_range.start),
                end_utf16: u16_at(t.raw_range.end),
                headers: t.headers,
                alignments: t
                    .alignments
                    .into_iter()
                    .map(|a| match a {
                        TableAlign::None => FolioTableAlign::None,
                        TableAlign::Left => FolioTableAlign::Left,
                        TableAlign::Center => FolioTableAlign::Center,
                        TableAlign::Right => FolioTableAlign::Right,
                    })
                    .collect(),
                rows: t
                    .rows
                    .into_iter()
                    .map(|cells| FolioTableRow { cells })
                    .collect(),
                start_line: t.start_line as u32,
                end_line: t.end_line as u32,
            })
            .collect();
        FolioLiveEnhancements {
            code_blocks,
            tables,
        }
    }

    pub fn export_note_markdown(&self, text: String) -> String {
        core_export_note_markdown(&text)
    }

    pub fn export_note_html(&self, text: String, title: String) -> String {
        core_export_note_html(&text, &title)
    }

    pub fn export_workspace_zip_to_path(
        &self,
        dest_path: String,
        note_path: Option<String>,
    ) -> Result<FolioExportStats, FolioFfiError> {
        let base = self.current_sync_folder()?;
        let filter = note_path.map(|p| vec![PathBuf::from(p)]);
        let (zip_bytes, stats) = core_export_notes_zip(&base, filter.as_deref(), true)?;
        let dest = PathBuf::from(&dest_path);
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| FolioFfiError::Io { detail: e.to_string() })?;
        }
        std::fs::write(&dest, &zip_bytes)
            .map_err(|e| FolioFfiError::Io { detail: e.to_string() })?;
        Ok(FolioExportStats {
            notes_exported: stats.notes_exported as u32,
            assets_bundled: stats.assets_bundled as u32,
            bytes_written: stats.bytes_written as u32,
        })
    }

    pub fn export_workspace_zip_bytes(
        &self,
        note_path: Option<String>,
    ) -> Result<Vec<u8>, FolioFfiError> {
        let base = self.current_sync_folder()?;
        let filter = note_path.map(|p| vec![PathBuf::from(p)]);
        let (zip_bytes, _stats) = core_export_notes_zip(&base, filter.as_deref(), true)?;
        Ok(zip_bytes)
    }

    pub fn app_lock_status(&self) -> Result<FolioAppLockStatus, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        Ok(map_app_lock_status(&cfg.app_lock))
    }

    pub fn set_app_lock_pin(
        &self,
        pin: String,
        idle_lock_minutes: u32,
        allow_biometric: bool,
    ) -> Result<FolioAppLockStatus, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        set_app_pin(&mut cfg.app_lock, &pin)?;
        cfg.app_lock.idle_lock_minutes = idle_lock_minutes;
        cfg.app_lock.allow_biometric = allow_biometric;
        save_config_at(&self.config_path(), &cfg)?;
        Ok(map_app_lock_status(&cfg.app_lock))
    }

    pub fn verify_app_lock_pin(&self, pin: String) -> Result<bool, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let cfg = self.load_stored_config()?;
        Ok(verify_app_pin(&cfg.app_lock, &pin))
    }

    pub fn update_app_lock_settings(
        &self,
        enabled: bool,
        idle_lock_minutes: u32,
        allow_biometric: bool,
    ) -> Result<FolioAppLockStatus, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        let has_pin = cfg.app_lock.pin_hash_b64.is_some();
        if enabled && !has_pin {
            return Err(FolioFfiError::Sync {
                detail: "set an app lock PIN before enabling lock".to_owned(),
            });
        }
        cfg.app_lock.enabled = enabled && has_pin;
        cfg.app_lock.idle_lock_minutes = idle_lock_minutes;
        cfg.app_lock.allow_biometric = allow_biometric;
        save_config_at(&self.config_path(), &cfg)?;
        Ok(map_app_lock_status(&cfg.app_lock))
    }

    pub fn clear_app_lock_pin(&self) -> Result<FolioAppLockStatus, FolioFfiError> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = self.load_stored_config()?;
        clear_app_pin(&mut cfg.app_lock);
        save_config_at(&self.config_path(), &cfg)?;
        Ok(map_app_lock_status(&cfg.app_lock))
    }

    pub fn is_note_locked(&self, text: String) -> bool {
        core_is_note_locked(&text)
    }

    pub fn lock_note_at_path(
        &self,
        path: String,
        passphrase: String,
    ) -> Result<String, FolioFfiError> {
        let target = PathBuf::from(&path);
        let raw = read_note(&target)?.raw_text;
        let locked = core_lock_note_markdown(&raw, &passphrase)?;
        write_note(&target, &locked, None, true)?;
        Ok(locked)
    }

    pub fn unlock_note_at_path(
        &self,
        path: String,
        passphrase: String,
    ) -> Result<String, FolioFfiError> {
        let target = PathBuf::from(&path);
        let raw = read_note(&target)?.raw_text;
        let plain = core_unlock_note_markdown(&raw, &passphrase)?;
        write_note(&target, &plain, None, true)?;
        Ok(plain)
    }

    pub fn unlock_note_markdown(
        &self,
        locked_text: String,
        passphrase: String,
    ) -> Result<String, FolioFfiError> {
        Ok(core_unlock_note_markdown(&locked_text, &passphrase)?)
    }
}

impl FolioEngine {
    fn current_sync_folder(&self) -> Result<PathBuf, FolioFfiError> {
        let cfg = {
            let _guard = self.config_lock.lock().unwrap();
            self.load_stored_config()?
        };
        Ok(cfg
            .sync
            .sync_folder
            .unwrap_or_else(|| self.default_sync_folder()))
    }

    fn resolve_sync_rel_path(&self, path_or_rel: &str) -> Result<(PathBuf, String), FolioFfiError> {
        let base = self.current_sync_folder()?;
        let p = Path::new(path_or_rel);
        if p.is_absolute() {
            let canon_base = canonical_path_key(&base);
            let canon_target = canonical_path_key(p);
            let rel = canon_target.strip_prefix(&canon_base).map_err(|_| FolioFfiError::Sync {
                detail: format!("path `{path_or_rel}` is outside sync folder"),
            })?;
            Ok((base, rel.to_string_lossy().replace('\\', "/")))
        } else {
            Ok((base, path_or_rel.replace('\\', "/")))
        }
    }
}

fn epoch_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn map_trash_item(item: folio_core::trash::TrashItem) -> FolioTrashItem {
    FolioTrashItem {
        id: item.id,
        kind: match item.kind {
            TrashKind::Note => FolioTrashKind::Note,
            TrashKind::Folder => FolioTrashKind::Folder,
        },
        original_rel_path: item.original_rel_path,
        title: item.title,
        deleted_at_epoch_secs: item.deleted_at_epoch_secs,
    }
}

fn map_app_lock_status(cfg: &folio_core::storage::config_store::AppLockConfig) -> FolioAppLockStatus {
    FolioAppLockStatus {
        enabled: cfg.enabled,
        has_pin: cfg.pin_hash_b64.is_some(),
        idle_lock_minutes: cfg.idle_lock_minutes,
        allow_biometric: cfg.allow_biometric,
    }
}

fn map_history_rev(rev: folio_core::history::HistoryRevision) -> FolioHistoryRevision {
    FolioHistoryRevision {
        rev_id: rev.rev_id,
        created_at_epoch_secs: rev.created_at_epoch_secs,
        byte_len: rev.byte_len as u32,
        summary: rev.summary,
    }
}

#[allow(dead_code)]
fn _keep_duration_used(_d: Duration) {}

#[cfg(test)]
mod tests {
    use super::*;
    use folio_core::storage::github_api::{GitHubUser, RepoInfo};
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
        fn get_authenticated_user(&self, _token: &str) -> Result<GitHubUser, StorageError> {
            Ok(GitHubUser {
                login: "alice".to_owned(),
                name: Some("Alice".to_owned()),
                email: Some("alice@example.com".to_owned()),
            })
        }
        fn list_owner_private_repos(
            &self,
            _token: &str,
        ) -> Result<Vec<folio_core::storage::github_api::RepoSummary>, StorageError> {
            Ok(vec![folio_core::storage::github_api::RepoSummary {
                name: "folio-notes".to_owned(),
                full_name: "alice/folio-notes".to_owned(),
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
                created: true,
            })
        }
    }

    #[test]
    fn ffi_rich_document_exports_utf16_styled_runs_and_image_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let span_open = "<span style=\"color:#ef4444;font-weight:bold;font-style:italic;text-decoration:underline;font-family:Georgia;font-size:20px\">";
        let md = format!(
            "🦀 {span_open}lake</span> ==coffee==\n\n<img src=\"assets/p.png\" alt=\"p\" width=\"320\" data-align=\"left\" data-x=\"25\" data-wrap=\"square\" />"
        );
        let blocks = engine.rich_document(md.clone());
        assert_eq!(blocks.len(), 2);

        let text_block = &blocks[0];
        assert_eq!(text_block.kind, FolioBlockKind::Text);
        assert_eq!(text_block.start_utf16, 0);
        let line = &text_block.lines[0];
        assert_eq!(line.runs.len(), 4);

        let lake = line.runs.iter().find(|r| r.text == "lake").unwrap();
        assert!(lake.style.bold && lake.style.italic && lake.style.underline);
        assert_eq!(lake.style.color.as_deref(), Some("#ef4444"));
        assert_eq!(lake.style.font_family.as_deref(), Some("Georgia"));
        assert_eq!(lake.style.font_size, Some(20.0));

        let utf16: Vec<u16> = md.encode_utf16().collect();
        let slice_utf16 = |start: u32, end: u32| {
            String::from_utf16(&utf16[start as usize..end as usize]).unwrap()
        };
        assert_eq!(slice_utf16(lake.raw_start_utf16, lake.raw_end_utf16), "lake");
        assert_eq!(
            slice_utf16(lake.outer_start_utf16, lake.outer_end_utf16),
            format!("{span_open}lake</span>")
        );
        // Emoji (2 UTF-16 units) + space shifts the raw offsets correctly.
        assert_eq!(lake.outer_start_utf16, 3);
        assert_eq!(
            lake.raw_start_utf16,
            3 + span_open.encode_utf16().count() as u32
        );

        let coffee = line.runs.iter().find(|r| r.text == "coffee").unwrap();
        assert_eq!(coffee.style.background_color.as_deref(), Some("#fef08a"));
        assert_eq!(slice_utf16(coffee.raw_start_utf16, coffee.raw_end_utf16), "coffee");
        assert_eq!(slice_utf16(coffee.outer_start_utf16, coffee.outer_end_utf16), "==coffee==");

        let image_block = &blocks[1];
        assert_eq!(image_block.kind, FolioBlockKind::Image);
        assert_eq!(image_block.src.as_deref(), Some("assets/p.png"));
        assert_eq!(image_block.alt.as_deref(), Some("p"));
        assert_eq!(image_block.width, Some(320));
        assert_eq!(image_block.height, None);
        assert_eq!(image_block.align, Some(FolioImageAlign::Left));
        assert_eq!(image_block.x_percent, 25);
        assert_eq!(image_block.wrap, Some(FolioImageWrap::Square));
        assert_eq!(
            slice_utf16(image_block.start_utf16, image_block.end_utf16),
            "<img src=\"assets/p.png\" alt=\"p\" width=\"320\" data-align=\"left\" data-x=\"25\" data-wrap=\"square\" />"
        );
    }

    #[test]
    fn ffi_inline_style_and_active_typing_edits_use_utf16_offsets_and_merge_spans() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let md = "Hi 🦀 bright world";
        let start = md[..md.find("bright").unwrap()].encode_utf16().count() as u32;
        let end = start + "bright".encode_utf16().count() as u32;
        let patch = FolioInlineStylePatch {
            font_family: Some("Georgia".to_owned()),
            font_family_clear: false,
            font_size: Some(20.0),
            font_size_clear: false,
            bold: Some(true),
            italic: Some(true),
            underline: Some(true),
            color: Some("#ef4444".to_owned()),
            color_clear: false,
            background_color: None,
            background_color_clear: false,
        };
        let edited = engine.apply_inline_style(md.to_owned(), start, end, patch);
        assert!(!edited.text.contains("<span"));
        let slice_utf16 = |text: &str, start: u32, end: u32| {
            let units: Vec<u16> = text.encode_utf16().collect();
            String::from_utf16(&units[start as usize..end as usize]).unwrap()
        };
        assert_eq!(slice_utf16(&edited.text, edited.start_utf16, edited.end_utf16), "bright");

        let active = engine.active_typing_style_at(edited.text.clone(), edited.end_utf16);
        assert!(active.bold && active.italic && active.underline);
        assert_eq!(active.color.as_deref(), Some("#ef4444"));
        assert_eq!(active.font_family.as_deref(), Some("Georgia"));
        assert_eq!(active.font_size, Some(20.0));

        let typed = engine.insert_styled_text(
            edited.text.clone(),
            edited.end_utf16,
            edited.end_utf16,
            "!".to_owned(),
            active.clone(),
        );
        assert!(!typed.text.contains("<span"));
        assert!(typed.text.starts_with("Hi 🦀 bright! world"));
        assert_eq!(
            slice_utf16(&typed.text, typed.cursor_utf16, typed.cursor_utf16),
            ""
        );

        let typed_more = engine.insert_styled_text(
            typed.text.clone(),
            typed.cursor_utf16,
            typed.cursor_utf16,
            "?".to_owned(),
            active,
        );
        assert!(!typed_more.text.contains("<span"));
        assert!(typed_more.text.starts_with("Hi 🦀 bright!? world"));

        // Turning Bold off on the styled run keeps italic/underline.
        let blocks = engine.rich_document(typed_more.text.clone());
        let run = match &blocks[0] {
            b if b.kind == FolioBlockKind::Text => b.lines[0]
                .runs
                .iter()
                .find(|r| r.text == "bright!?")
                .unwrap()
                .clone(),
            _ => panic!("expected text block"),
        };
        let unbold_patch = FolioInlineStylePatch {
            font_family: None,
            font_family_clear: false,
            font_size: None,
            font_size_clear: false,
            bold: Some(false),
            italic: None,
            underline: None,
            color: None,
            color_clear: false,
            background_color: None,
            background_color_clear: false,
        };
        let unbold = engine.apply_inline_style(
            typed_more.text.clone(),
            run.raw_start_utf16,
            run.raw_end_utf16,
            unbold_patch,
        );
        assert!(!unbold.text.contains("<span"));
        let unbold_blocks = engine.rich_document(unbold.text.clone());
        let unbold_run = match &unbold_blocks[0] {
            b if b.kind == FolioBlockKind::Text => b.lines[0]
                .runs
                .iter()
                .find(|r| r.text == "bright!?")
                .unwrap()
                .clone(),
            _ => panic!("expected text block"),
        };
        assert!(unbold_run.style.italic);
        assert!(!unbold_run.style.bold);

        let cleared_range = engine.rich_document(edited.text.clone());
        let edited_run = match &cleared_range[0] {
            b if b.kind == FolioBlockKind::Text => b.lines[0]
                .runs
                .iter()
                .find(|r| r.text == "bright")
                .unwrap()
                .clone(),
            _ => panic!("expected text block"),
        };
        let cleared_plain = engine.clear_inline_style(
            edited.text.clone(),
            edited_run.outer_start_utf16,
            edited_run.outer_end_utf16,
        );
        assert_eq!(cleared_plain.text, md);
    }

    #[test]
    fn ffi_image_attrs_and_insertion_roundtrip_with_utf16_ranges() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let md = "Before 🦀 after";
        let target = md.find("after").unwrap();
        let target_utf16 = md[..target].encode_utf16().count() as u32;
        let markup = engine.serialize_image_tag(
            "assets/sun.png".to_owned(),
            "sun".to_owned(),
            Some(320),
            FolioImageAlign::Left,
            25,
            FolioImageWrap::Square,
        );
        assert_eq!(
            markup,
            "<img src=\"assets/sun.png\" alt=\"sun\" width=\"320\" data-align=\"left\" data-x=\"25\" data-wrap=\"square\" />"
        );
        assert_eq!(
            engine.serialize_image_tag(
                "assets/a.png".to_owned(),
                "a".to_owned(),
                None,
                FolioImageAlign::Center,
                50,
                FolioImageWrap::Break,
            ),
            "![a](assets/a.png)"
        );

        let inserted = engine.insert_image_at(md.to_owned(), target_utf16, markup.clone());
        assert!(inserted.text.contains("Before 🦀\n\n"));
        assert!(!inserted.text.contains("<img"));
        let utf16: Vec<u16> = inserted.text.encode_utf16().collect();
        let slice = |start: u32, end: u32| {
            String::from_utf16(&utf16[start as usize..end as usize]).unwrap()
        };
        assert_eq!(slice(inserted.start_utf16, inserted.end_utf16), "![sun](assets/sun.png)");

        let updated = engine.update_image_attrs(
            inserted.text.clone(),
            inserted.start_utf16,
            inserted.end_utf16,
            Some(480),
            Some(260),
            FolioImageAlign::Full,
            75,
            FolioImageWrap::Break,
        );
        assert!(!updated.text.contains("<img"));
        let docs = engine.rich_document(updated.text.clone());
        let img_block = docs.into_iter().find(|b| b.kind == FolioBlockKind::Image).unwrap();
        assert_eq!(img_block.width, Some(480));
        assert_eq!(img_block.height, Some(260));
        assert_eq!(img_block.x_percent, 75);
        assert_eq!(img_block.wrap, Some(FolioImageWrap::Break));

        let resized = engine.compute_memory_resize(
            FolioImageResizeHandle::BottomRight,
            480.0,
            260.0,
            true,
            120.0,
            65.0,
            720.0,
        );
        assert_eq!(resized.width, 600);
        assert_eq!(resized.height, Some(325));

        let removed = engine.remove_image_anchor(
            updated.text.clone(),
            img_block.start_utf16,
            img_block.end_utf16,
        );
        assert_eq!(removed.text, "Before 🦀\n\nafter");
    }

    #[test]
    fn ffi_query_note_list_and_monthly_heatmap_reflect_sync_folder() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let j = engine.create_daily_journal("2026-12-26".to_owned()).unwrap();
        engine
            .save_journal(
                j.iso_date,
                "# Dec 26, 2026\n\nQuiet focus day\n".to_owned(),
                Some(5),
                true,
            )
            .unwrap();
        let _folder = engine.create_folder("Ideas".to_owned()).unwrap();
        let note = engine
            .create_regular_note(Some("Ideas".to_owned()), "roadmap".to_owned())
            .unwrap();

        let all = engine
            .query_note_list(FolioNoteListFilter {
                scope: FolioNoteListScope::AllNotes,
                search_query: String::new(),
                sort: FolioNoteSortOrder::TitleAsc,
            })
            .unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|c| c.path == note.path));

        let heatmap = engine.monthly_heatmap(2026, 12).unwrap();
        assert_eq!(heatmap.days.len(), 31);
        let d26 = &heatmap.days[25];
        assert!(d26.has_journal);
        assert_eq!(d26.mood, Some(5));
    }

    #[test]
    fn ffi_metadata_patch_tags_colors_pins_archive_and_facets() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let folder = engine.create_folder("Plans".to_owned()).unwrap();
        let note = engine
            .create_regular_note(Some("Plans".to_owned()), "roadmap".to_owned())
            .unwrap();
        let meta = engine
            .update_note_metadata_at_path(
                note.path.clone(),
                FolioNoteMetadataPatch {
                    pinned: Some(true),
                    color: Some(FolioNoteColor::Green),
                    add_tag: Some("#Roadmap".to_owned()),
                    weather: Some("Clear".to_owned()),
                    location: Some("Office".to_owned()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(meta.pinned);
        assert_eq!(meta.color, Some(FolioNoteColor::Green));
        assert_eq!(meta.tags, vec!["roadmap".to_owned()]);
        assert_eq!(meta.weather.as_deref(), Some("Clear"));
        assert_eq!(meta.location.as_deref(), Some("Office"));

        let facets = engine.workspace_facets().unwrap();
        assert_eq!(
            facets.tags,
            vec![FolioTagCount {
                tag: "roadmap".to_owned(),
                count: 1,
            }]
        );
        assert_eq!(
            facets.colors,
            vec![FolioColorCount {
                color: FolioNoteColor::Green,
                count: 1,
            }]
        );

        let tagged = engine
            .query_note_list(FolioNoteListFilter {
                scope: FolioNoteListScope::Tag {
                    tag: "roadmap".to_owned(),
                },
                search_query: String::new(),
                sort: FolioNoteSortOrder::TitleAsc,
            })
            .unwrap();
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].path, note.path);
        let _ = folder;
    }

    #[test]
    fn ffi_saves_memory_image_bytes_and_resolves_asset_path() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let encode_png = |w: u32, h: u32| {
            let img = image::RgbImage::new(w, h);
            let mut cursor = std::io::Cursor::new(Vec::new());
            img.write_to(&mut cursor, image::ImageFormat::Png).unwrap();
            cursor.into_inner()
        };

        let saved = engine
            .save_memory_image_bytes(encode_png(400, 300), "day".to_owned(), None)
            .unwrap();
        assert_eq!(saved.width, 400);
        assert_eq!(saved.height, 300);
        assert!(!saved.resized);
        assert!(std::path::Path::new(&saved.disk_path).starts_with(
            dir.path().join("assets")
        ));
        assert!(saved.markdown_src.starts_with("assets/"));
        assert!(std::path::Path::new(&saved.disk_path).is_file());

        let resolved = engine
            .resolve_asset_path(saved.markdown_src.clone(), None)
            .expect("saved asset resolves");
        assert_eq!(
            std::fs::canonicalize(resolved).unwrap(),
            std::fs::canonicalize(&saved.disk_path).unwrap()
        );
        assert!(engine.resolve_asset_path("assets/missing.png".to_owned(), None).is_none());

        let journal_path = dir
            .path()
            .join("sync_repo")
            .join("journals")
            .join("2026-01-01.md");
        std::fs::create_dir_all(journal_path.parent().unwrap()).unwrap();
        let big = engine
            .save_memory_image_bytes(
                encode_png(2200, 1100),
                "big".to_owned(),
                Some(journal_path.display().to_string()),
            )
            .unwrap();
        assert!(big.resized);
        assert_eq!((big.width, big.height), (1920, 960));
        assert!(big.markdown_src.starts_with("../assets/"));
    }

    #[test]
    fn ffi_config_exposes_and_persists_editor_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let initial = engine.config().unwrap();
        assert!(!initial.editor_font_family.is_empty());
        assert_eq!(initial.editor_text_color, None);
        assert_eq!(initial.editor_accent_color, None);
        assert_eq!(initial.default_highlight_color, None);

        let updated = engine
            .set_editor_defaults(
                Some("Georgia".to_owned()),
                Some(18.0),
                Some("#f8fafc".to_owned()),
                false,
                Some("#38bdf8".to_owned()),
                false,
                Some("#fef08a".to_owned()),
                false,
            )
            .unwrap();
        assert_eq!(updated.editor_font_family, "Georgia");
        assert_eq!(updated.editor_font_size, 18.0);
        assert_eq!(updated.editor_line_height, 28.0);
        assert_eq!(updated.editor_text_color.as_deref(), Some("#f8fafc"));
        assert_eq!(updated.editor_accent_color.as_deref(), Some("#38bdf8"));
        assert_eq!(updated.default_highlight_color.as_deref(), Some("#fef08a"));

        let reloaded = engine.config().unwrap();
        assert_eq!(reloaded.editor_font_family, "Georgia");
        assert_eq!(reloaded.editor_font_size, 18.0);
        assert_eq!(reloaded.editor_text_color.as_deref(), Some("#f8fafc"));

        let cleared = engine
            .set_editor_defaults(None, None, None, true, None, true, None, true)
            .unwrap();
        assert_eq!(cleared.editor_font_family, "Georgia");
        assert_eq!(cleared.editor_text_color, None);
        assert_eq!(cleared.editor_accent_color, None);
        assert_eq!(cleared.default_highlight_color, None);
    }

    #[test]
    fn ffi_update_preferences_default_on_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let tokens = Box::new(MemoryFfiTokens::default());
        let engine = FolioEngine::new(dir.path().display().to_string(), tokens);

        let initial = engine.config().unwrap();
        assert!(initial.check_updates_on_startup);
        assert!(!initial.startup_prompt_answered);
        assert!(!initial.launch_on_startup);

        let updated = engine
            .set_update_preferences(Some(false), Some(true), Some(true))
            .unwrap();
        assert!(!updated.check_updates_on_startup);
        assert!(updated.startup_prompt_answered);
        assert!(updated.launch_on_startup);

        let reloaded = engine.config().unwrap();
        assert!(!reloaded.check_updates_on_startup);
        assert!(reloaded.startup_prompt_answered);
        assert!(reloaded.launch_on_startup);

        let toggled = engine.set_update_preferences(Some(true), None, None).unwrap();
        assert!(toggled.check_updates_on_startup);
        assert!(toggled.launch_on_startup);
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

        let discovery = engine.list_private_repos("ghp_123".to_owned()).unwrap();
        assert_eq!(discovery.owner, "alice");
        assert_eq!(discovery.repo_names, vec!["folio-notes".to_owned()]);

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

    #[test]
    fn ffi_slice3_trash_history_diff_and_backlinks_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let engine = FolioEngine::new(
            dir.path().display().to_string(),
            Box::new(MemoryFfiTokens::default()),
        );
        engine.create_folder("work".to_owned()).unwrap();
        let alpha_path = engine
            .create_regular_note(Some("work".to_owned()), "Alpha".to_owned())
            .unwrap()
            .path;
        let beta_path = engine
            .create_regular_note(None, "Beta".to_owned())
            .unwrap()
            .path;

        std::fs::write(&beta_path, "# Beta\nTarget note body.\n").unwrap();
        let v1 = "# Alpha\nInitial [[Beta]] link.\n";
        let v2 = "# Alpha\nUpdated [[Beta|Beta Note]] link.\n";
        std::fs::write(&alpha_path, v1).unwrap();
        let rev1 = engine
            .record_note_history(alpha_path.clone(), v1.to_owned())
            .unwrap()
            .unwrap();
        std::fs::write(&alpha_path, v2).unwrap();
        engine
            .record_note_history(alpha_path.clone(), v2.to_owned())
            .unwrap()
            .unwrap();

        let revs = engine.list_note_history(alpha_path.clone()).unwrap();
        assert_eq!(revs.len(), 2);

        let hunks = engine
            .diff_note_revision(alpha_path.clone(), rev1.rev_id.clone(), v2.to_owned())
            .unwrap();
        assert!(!hunks.is_empty());

        let beta_relations = engine.note_links_and_backlinks(beta_path.clone()).unwrap();
        assert_eq!(beta_relations.backlinks.len(), 1);
        assert_eq!(beta_relations.backlinks[0].source_title, "Alpha");
        assert_eq!(
            engine
                .resolve_wikilink_path("work/Alpha".to_owned())
                .unwrap()
                .as_deref(),
            Some(alpha_path.as_str())
        );

        let trashed = engine.move_to_trash(alpha_path.clone()).unwrap();
        assert!(!std::path::Path::new(&alpha_path).exists());
        assert_eq!(engine.list_trash().unwrap().len(), 1);

        let restored = engine.restore_from_trash(trashed.id).unwrap();
        assert_eq!(restored, alpha_path);
        assert!(std::path::Path::new(&alpha_path).is_file());

        let restored_text = engine
            .restore_note_revision(alpha_path.clone(), rev1.rev_id)
            .unwrap();
        assert_eq!(restored_text, v1);

        // Saving a draft image then discarding its markdown removes the unreferenced asset.
        let tiny_png = {
            let mut buf = Vec::new();
            let img = image::RgbaImage::new(8, 8);
            img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .unwrap();
            buf
        };
        let draft_asset = engine
            .save_memory_image_bytes(tiny_png, "draft".to_owned(), None)
            .unwrap();
        assert!(std::path::Path::new(&draft_asset.disk_path).is_file());
        let removed_count = engine
            .cleanup_discarded_note_assets(
                format!("# Draft\n\n![d]({})\n", draft_asset.markdown_src),
                None,
            )
            .unwrap();
        assert_eq!(removed_count, 1);
        assert!(!std::path::Path::new(&draft_asset.disk_path).exists());
        assert_eq!(engine.purge_expired_history().unwrap(), 0);
    }

    #[test]
    fn ffi_slice4_mood_insights_memory_gallery_and_reminders_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let engine = FolioEngine::new(
            dir.path().display().to_string(),
            Box::new(MemoryFfiTokens::default()),
        );
        let today = engine.today_iso();
        let j = engine.create_daily_journal(today.clone()).unwrap();

        let encode_png = |w: u32, h: u32| {
            let img = image::RgbImage::new(w, h);
            let mut cursor = std::io::Cursor::new(Vec::new());
            img.write_to(&mut cursor, image::ImageFormat::Png).unwrap();
            cursor.into_inner()
        };
        let saved_img = engine
            .save_memory_image_bytes(encode_png(200, 150), "daypic".to_owned(), Some(j.file_path.clone()))
            .unwrap();
        engine
            .save_journal(
                today.clone(),
                format!("# {today}\n\n![Day pic]({})\n", saved_img.markdown_src),
                Some(5),
                true,
            )
            .unwrap();
        engine
            .update_note_metadata_at_path(
                j.file_path.clone(),
                FolioNoteMetadataPatch {
                    weather: Some("Sunny".to_owned()),
                    reminder: Some("2020-01-01 08:00".to_owned()),
                    ..Default::default()
                },
            )
            .unwrap();

        let insights = engine.mood_insights(Some(30)).unwrap();
        assert_eq!(insights.total_rated_entries, 1);
        assert_eq!(insights.average_mood_x100, 500);
        assert_eq!(insights.current_streak_days, 1);
        assert_eq!(insights.weather_breakdown[0].weather, "Sunny");

        let gallery = engine.scan_memory_gallery().unwrap();
        assert_eq!(gallery.len(), 1);
        assert_eq!(gallery[0].alt, "Day pic");
        assert!(gallery[0].is_journal);

        engine.set_daily_journal_reminder(true, 21, 15).unwrap();
        let habit = engine.daily_journal_reminder().unwrap();
        assert!(habit.enabled);
        assert_eq!((habit.hour, habit.minute), (21, 15));

        let reminders = engine.list_reminders().unwrap();
        assert!(reminders.iter().any(|r| r.is_due && r.repeat == FolioReminderRepeat::Once));

        let snoozed = engine.snooze_note_reminder(j.file_path.clone(), 15).unwrap();
        assert!(!snoozed.is_empty());
    }

    #[test]
    fn ffi_slice5_live_blocks_and_export_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let engine = FolioEngine::new(
            dir.path().display().to_string(),
            Box::new(MemoryFfiTokens::default()),
        );
        let note = engine
            .create_regular_note(None, "ChecklistNote".to_owned())
            .unwrap();
        let md = "# Spec\n\n> [!TIP] Great tip\n\n- [ ] Task A\n\n```python\nprint(1)\n```\n\n| K | V |\n| --- | --- |\n| A | 1 |\n\n<!-- folio:meta {\"v\":1} -->\n";
        engine
            .write_note(note.path.clone(), md.to_owned(), None, true)
            .unwrap();

        let off = md.find("Task A").unwrap() as u32;
        let toggled = engine.toggle_checklist(md.to_owned(), off).unwrap();
        assert!(toggled.text.contains("- [x] Task A"));

        let blocks = engine.rich_document(toggled.text.clone());
        let text_lines = &blocks[0].lines;
        assert!(text_lines.iter().any(|l| l.callout_kind == Some(FolioCalloutKind::Tip)));
        assert!(text_lines.iter().any(|l| l.checklist_checked == Some(true)));

        let enh = engine.live_enhancements(toggled.text.clone());
        assert_eq!(enh.code_blocks.len(), 1);
        assert_eq!(enh.code_blocks[0].code_text, "print(1)");
        assert_eq!(enh.tables.len(), 1);
        assert_eq!(enh.tables[0].headers, vec!["K", "V"]);

        let clean_md = engine.export_note_markdown(toggled.text.clone());
        assert!(!clean_md.contains("<!-- folio:meta"));
        let html = engine.export_note_html(toggled.text, "Spec".to_owned());
        assert!(html.contains("<table>"));

        let zip_out = dir.path().join("backup.zip");
        let stats = engine
            .export_workspace_zip_to_path(zip_out.display().to_string(), None)
            .unwrap();
        assert_eq!(stats.notes_exported, 1);
        assert!(zip_out.is_file());
    }

    #[test]
    fn ffi_slice6_app_lock_and_locked_note_vault_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let engine = FolioEngine::new(
            dir.path().display().to_string(),
            Box::new(MemoryFfiTokens::default()),
        );

        let initial = engine.app_lock_status().unwrap();
        assert!(!initial.enabled);
        assert!(!initial.has_pin);

        let status = engine.set_app_lock_pin("4242".to_owned(), 5, true).unwrap();
        assert!(status.enabled);
        assert!(status.has_pin);
        assert_eq!(status.idle_lock_minutes, 5);
        assert!(status.allow_biometric);
        assert!(engine.verify_app_lock_pin("4242".to_owned()).unwrap());
        assert!(!engine.verify_app_lock_pin("0000".to_owned()).unwrap());

        let note = engine
            .create_regular_note(None, "SecretVault".to_owned())
            .unwrap();
        let secret_md = "---\ntags:\n  - private\npinned: true\n---\n\n# SecretVault\n\nPrivate bank PIN 9911.\n";
        engine
            .write_note(note.path.clone(), secret_md.to_owned(), None, true)
            .unwrap();

        let locked_md = engine
            .lock_note_at_path(note.path.clone(), "hunter2".to_owned())
            .unwrap();
        assert!(engine.is_note_locked(locked_md.clone()));
        assert!(!locked_md.contains("Private bank PIN"));

        let cards = engine
            .query_note_list(FolioNoteListFilter {
                scope: FolioNoteListScope::AllNotes,
                search_query: String::new(),
                sort: FolioNoteSortOrder::TitleAsc,
            })
            .unwrap();
        let card = cards.iter().find(|c| c.path == note.path).unwrap();
        assert!(card.locked);
        assert!(card.pinned);
        assert_eq!(card.tags, vec!["private".to_owned()]);
        assert!(card.snippet.contains("Locked note"));

        assert!(
            engine
                .unlock_note_markdown(locked_md.clone(), "wrong-pass".to_owned())
                .is_err()
        );
        let temp_plain = engine
            .unlock_note_markdown(locked_md, "hunter2".to_owned())
            .unwrap();
        assert!(temp_plain.contains("Private bank PIN 9911."));

        let restored = engine
            .unlock_note_at_path(note.path.clone(), "hunter2".to_owned())
            .unwrap();
        assert!(!engine.is_note_locked(restored.clone()));
        assert!(restored.contains("Private bank PIN 9911."));

        let cleared = engine.clear_app_lock_pin().unwrap();
        assert!(!cleared.enabled);
        assert!(!cleared.has_pin);
    }

    #[test]
    fn android_ca_bundle_extracts_deduplicates_and_prefers_existing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let apex_dir = tmp.path().join("apex_cacerts");
        let sys_dir = tmp.path().join("sys_cacerts");
        let data_dir = tmp.path().join("folio_data");
        std::fs::create_dir_all(&apex_dir).unwrap();
        std::fs::create_dir_all(&sys_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();

        let pem_a = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----";
        let pem_b = "-----BEGIN CERTIFICATE-----\nBBBB\n-----END CERTIFICATE-----";
        std::fs::write(
            apex_dir.join("11111111.0"),
            format!("Certificate:\n    Subject: CN=CA1\n{pem_a}\nSHA1 Fingerprint=00:11\n"),
        )
        .unwrap();
        std::fs::write(sys_dir.join("11111111.0"), pem_a).unwrap();
        std::fs::write(sys_dir.join("22222222.0"), pem_b).unwrap();

        let built = resolve_android_ssl_cert_file(&data_dir, &[&apex_dir, &sys_dir]).unwrap();
        let contents = std::fs::read_to_string(&built).unwrap();
        assert_eq!(contents.matches("-----BEGIN CERTIFICATE-----").count(), 2);
        assert!(contents.contains("AAAA"));
        assert!(contents.contains("BBBB"));

        // Existing non-empty ca-certificates.pem (exported by Android TrustManagerFactory) takes priority.
        let custom = "-----BEGIN CERTIFICATE-----\nKOTLIN\n-----END CERTIFICATE-----\n";
        std::fs::write(data_dir.join("ca-certificates.pem"), custom).unwrap();
        let preferred = resolve_android_ssl_cert_file(&data_dir, &[&apex_dir, &sys_dir]).unwrap();
        assert_eq!(std::fs::read_to_string(preferred).unwrap(), custom);
    }

    #[test]
    fn android_mozilla_roots_and_lossy_der_ca_extraction_work() {
        let tmp = tempfile::tempdir().unwrap();
        let mozilla_pem = tmp.path().join("mozilla-roots.pem");
        let count = write_mozilla_roots_pem(&mozilla_pem).unwrap();
        assert!(count > 100, "expected Mozilla root CAs, got {count}");
        let moz_contents = std::fs::read_to_string(&mozilla_pem).unwrap();
        assert_eq!(
            moz_contents.matches("-----BEGIN CERTIFICATE-----").count(),
            count
        );

        let ca_dir = tmp.path().join("cacerts");
        std::fs::create_dir_all(&ca_dir).unwrap();
        let pem_a = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----";
        // File with non-UTF-8 bytes in OpenSSL header comment should still be parsed
        let mut non_utf8 = b"Certificate:\n    Subject: CN=Caf\xff\xfe\n".to_vec();
        non_utf8.extend_from_slice(pem_a.as_bytes());
        std::fs::write(ca_dir.join("11111111.0"), non_utf8).unwrap();
        // Raw DER certificate file (ASN.1 SEQUENCE starting with 0x30) should convert to PEM
        let der_bytes = [0x30u8, 0x82, 0x01, 0x0a, 0x02, 0x01, 0x01];
        std::fs::write(ca_dir.join("22222222.0"), der_bytes).unwrap();

        let out_file = tmp.path().join("device-cas.pem");
        let built = build_ca_bundle_from_dirs(&[&ca_dir], &out_file).unwrap();
        let device_pem = std::fs::read_to_string(&built).unwrap();
        assert_eq!(device_pem.matches("-----BEGIN CERTIFICATE-----").count(), 2);
        assert!(device_pem.contains("AAAA"));
    }
}
