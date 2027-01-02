use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, NaiveDate};
use gpui::{
    AnyElement, App, ClipboardEntry, ClipboardItem, Context, Entity, FocusHandle, Focusable, Image,
    ImageFormat, IntoElement, ParentElement, PathPromptOptions, Styled, Subscription, Window, div,
    prelude::*, px, rgb,
};

use crate::app::actions::*;
use crate::app::analytics::compute_mood_insights;
use crate::app::config::Config;
use crate::app::export::{ExportFormat, export_note_html, export_note_markdown, export_notes_zip};
use crate::app::history::{
    HISTORY_RETENTION_DAYS, diff_revisions, list_revisions, purge_all_expired_history,
    read_revision, record_revision, restore_revision,
};
use crate::app::index::{NoteListFilter, NoteListScope, NoteSortOrder, WorkspaceIndex};
use crate::app::journal::{
    compose_journal_preserving_metadata, create_daily_journal, default_notes_folder,
    discard_empty_journal, is_disk_journal_empty, is_journal_content_empty, journal_base_folder,
    journal_file_path, split_journal_content,
};
use crate::app::links::resolve_wikilink_target;
use crate::app::metadata::{
    NoteMetadata, NoteMetadataPatch, apply_note_metadata_patch, split_note_metadata,
};
use crate::app::reminders::{ReminderItem, collect_reminders, snooze_reminder_timestamp};
use crate::app::security::{
    clear_app_pin, is_note_locked, set_app_pin, unlock_note_markdown, verify_app_pin,
};
use crate::app::sidebar::{
    SidebarScan, create_favorite_category, create_folder_in_sync, create_regular_note_in_folder,
    scan_sync_folder_contents, toggle_favorite_in_category,
};
use crate::app::sync::{
    PERIODIC_SYNC_INTERVAL, SyncCoordinator, SyncCycleReport, SyncStatus, apply_pull_to_workspace,
    is_path_in_sync_folder, next_sync_interval,
};
use crate::app::theme::Theme;
use crate::app::updater::{
    UpdateStatus, apply_startup_launch, check_windows_update, current_exe_path,
    download_windows_update, launch_windows_installer,
};
use crate::app::trash::{
    DEFAULT_TRASH_RETENTION_DAYS, TrashItem, delete_forever, empty_trash, list_trash,
    move_to_trash, purge_expired_trash, restore_from_trash,
};
use crate::app::workspace::{TabId, WorkspaceState};
use crate::core::note::{Note, NoteId};
use crate::storage::assets::{
    MemoryGalleryItem, MigratedNoteAssets, delete_unreferenced_assets_for_markdowns,
    is_supported_image_path, migrate_note_assets_to_sync_folder, scan_memory_gallery,
};
use crate::storage::config_store::{DEFAULT_SYNC_REPO_NAME, SyncConfig};
use crate::storage::error::StorageError;
use crate::storage::file_io::{ensure_markdown_extension, read_note, write_note};
use crate::storage::git_sync::{has_pending_sync, is_syncable_disk_path_in_sync_folder};
use crate::storage::platform::{app_config_dir, canonical_path_key, default_line_ending};

use super::command_palette::{
    CommandEntry, CommandKind, CommandPaletteActions, CommandPaletteState, PaletteAction,
    PaletteKeyOutcome, build_palette_entries, filter_palette_entries, render_command_palette,
};
use super::editor_view::{AssetSavedCallback, EditorView, WikiLinkCallback};
use super::icons::{FolioIcon, lucide_icon};
use super::format_toolbar::{
    FormatToolbarActions, FormatToolbarProps, FormatToolbarState, render_format_toolbar,
};
use super::insights_gallery::{
    GalleryContextAction, MemoryGalleryActions, MemoryGalleryModalState, MoodInsightsActions,
    MoodInsightsModalState, render_memory_gallery_modal, render_mood_insights_modal,
};
use super::journal_view::{
    JournalUiState, JournalViewActions, render_journal_view, shift_week,
};
use super::note_list_pane::{NoteListActions, NoteListUiState, render_note_list_pane};
use super::primitives::{confirm_modal, toast_banner};
use super::properties_drawer::{
    DrawerField, PropertiesDrawerActions, PropertiesDrawerState, render_properties_drawer,
};
use super::security_modals::{
    AppLockOverlayActions, AppLockPromptState, AppLockSettingsActions,
    LockedNoteUnlockActions, LockedNoteUnlockState, render_app_lock_overlay,
    render_locked_note_card,
};
use super::settings_modal::{
    SettingsCategory, SettingsModalActions, SettingsModalState, render_settings_modal,
};
use super::sidebar::{SidebarActions, SidebarInlineInput, SidebarUiState, render_sidebar};
use super::startup_prompt::{StartupLaunchPromptActions, render_startup_launch_prompt};
use super::status_bar::render_status_bar;
use super::sync_modal::{ModalField, SyncModalActions};
use super::tab_bar::render_tab_bar;

#[derive(Clone, Debug)]
enum PendingModal {
    CloseDirtyTab {
        tab_id: TabId,
        title: String,
        close_window_after: bool,
    },
    OverwriteModified {
        tab_id: TabId,
        path: PathBuf,
    },
    ClosingSync,
    CloseOfflinePrompt {
        reason: String,
    },
    EmptyJournalPrompt {
        target_date: NaiveDate,
        target_week_anchor: NaiveDate,
    },
}

fn app_index_cache_path() -> PathBuf {
    app_config_dir()
        .unwrap_or_else(default_notes_folder)
        .join("index.json")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResponsivePaneVisibility {
    pub show_sidebar: bool,
    pub show_note_list: bool,
    pub show_properties: bool,
    pub show_chrome: bool,
}

pub fn compute_pane_layout(
    viewport_width: f32,
    zen_mode: bool,
    sidebar_open: bool,
    note_list_open: bool,
    properties_open: bool,
) -> ResponsivePaneVisibility {
    if zen_mode {
        return ResponsivePaneVisibility {
            show_sidebar: false,
            show_note_list: false,
            show_properties: false,
            show_chrome: false,
        };
    }
    if viewport_width < 920.0 {
        return ResponsivePaneVisibility {
            show_sidebar: false,
            show_note_list: false,
            show_properties: false,
            show_chrome: true,
        };
    }
    if viewport_width < 1280.0 {
        return ResponsivePaneVisibility {
            show_sidebar: sidebar_open,
            show_note_list: note_list_open && !properties_open,
            show_properties: properties_open,
            show_chrome: true,
        };
    }
    ResponsivePaneVisibility {
        show_sidebar: sidebar_open,
        show_note_list: note_list_open,
        show_properties: properties_open,
        show_chrome: true,
    }
}

/// Root window shell coordinating `TabBar`, `Sidebar`, `NoteListPane`, `EditorView`, `PropertiesDrawer`, `StatusBar`, and modals.
pub struct NotepadWindow {
    root_focus: FocusHandle,
    workspace: Entity<WorkspaceState>,
    editor: Entity<EditorView>,
    journals_active: bool,
    journal: JournalUiState,
    journal_mood: Option<u8>,
    journal_explicitly_kept: bool,
    journal_note: Option<Entity<Note>>,
    journal_editor: Option<Entity<EditorView>>,
    journal_autosave_gen: u64,
    _journal_observation: Option<Subscription>,
    sidebar: SidebarUiState,
    sidebar_scan: SidebarScan,
    note_list: NoteListUiState,
    workspace_index: WorkspaceIndex,
    trash_items: Vec<TrashItem>,
    reminders: Vec<ReminderItem>,
    dismissed_reminder_ids: HashSet<String>,
    notified_reminder_ids: HashSet<String>,
    properties: PropertiesDrawerState,
    mood_insights_modal: Option<MoodInsightsModalState>,
    memory_gallery_modal: Option<MemoryGalleryModalState>,
    toast_message: Option<String>,
    pending_modal: Option<PendingModal>,
    sync_coordinator: SyncCoordinator,
    sync_status: SyncStatus,
    settings_modal: Option<SettingsModalState>,
    format_toolbar: FormatToolbarState,
    debounce_generation: u64,
    sync_in_flight: bool,
    close_sync_bypassed: bool,
    allow_close: bool,
    app_lock_prompt: Option<AppLockPromptState>,
    locked_note_unlock: LockedNoteUnlockState,
    temp_unlocked_notes: HashMap<PathBuf, String>,
    last_activity: Instant,
    zen_mode: bool,
    command_palette: Option<CommandPaletteState>,
    update_status: UpdateStatus,
    pending_update_installer: Option<PathBuf>,
    update_check_in_flight: bool,
    startup_launch_prompt: bool,
}

impl NotepadWindow {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace = cx.new(|_| WorkspaceState::new());
        let fallback_note = cx.new(|_| Note::new_scratch(NoteId(0), "Untitled.md".to_owned(), default_line_ending()));
        let editor = cx.new(|cx| EditorView::new(fallback_note, cx));

        let sync_coordinator = SyncCoordinator::default_production();
        let sync_cfg = cx.global::<Config>().sync.clone();
        let is_connected = sync_cfg.github_username.is_some()
            && sync_cfg.sync_folder.is_some()
            && sync_coordinator.has_stored_token();
        let sync_status = if is_connected {
            SyncStatus::Syncing
        } else {
            SyncStatus::NotConnected
        };

        let sidebar = SidebarUiState::new(cx);
        let base_folder = journal_base_folder(&sync_cfg);
        let sidebar_scan = scan_sync_folder_contents(&base_folder);
        let index_cache_path = app_index_cache_path();
        let workspace_index = WorkspaceIndex::load_or_scan(
            &base_folder,
            &cx.global::<Config>().favorite_categories,
            &index_cache_path,
        );
        let _ = purge_expired_trash(
            &base_folder,
            Self::epoch_secs_now(),
            DEFAULT_TRASH_RETENTION_DAYS,
        );
        let trash_items = list_trash(&base_folder).unwrap_or_default();
        let reminders = collect_reminders(
            &workspace_index,
            &cx.global::<Config>().daily_reminder,
            Local::now().naive_local(),
        );
        let properties = PropertiesDrawerState::new(cx);

        let view_entity = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            view_entity
                .update(cx, |this, cx| this.handle_window_should_close(window, cx))
                .unwrap_or(true)
        });

        let app_lock_cfg = &cx.global::<Config>().app_lock;
        let startup_locked = app_lock_cfg.enabled && app_lock_cfg.pin_hash_b64.is_some();
        let app_lock_prompt = startup_locked.then(|| AppLockPromptState::new(cx));
        let startup_cfg = cx.global::<Config>().0.clone();
        let show_startup_prompt = !startup_cfg.startup_prompt_answered;
        let locked_note_unlock = LockedNoteUnlockState::new(cx);

        let journal = JournalUiState::default();
        let mut this = Self {
            root_focus: cx.focus_handle(),
            workspace,
            editor,
            journals_active: true,
            journal,
            journal_mood: None,
            journal_explicitly_kept: false,
            journal_note: None,
            journal_editor: None,
            journal_autosave_gen: 0,
            _journal_observation: None,
            sidebar,
            sidebar_scan,
            note_list: NoteListUiState::default(),
            workspace_index,
            trash_items,
            reminders,
            dismissed_reminder_ids: HashSet::new(),
            notified_reminder_ids: HashSet::new(),
            properties,
            mood_insights_modal: None,
            memory_gallery_modal: None,
            toast_message: None,
            pending_modal: None,
            sync_coordinator,
            sync_status,
            settings_modal: None,
            format_toolbar: FormatToolbarState::new(cx),
            debounce_generation: 0,
            sync_in_flight: is_connected,
            close_sync_bypassed: false,
            allow_close: false,
            app_lock_prompt,
            locked_note_unlock,
            temp_unlocked_notes: HashMap::new(),
            last_activity: Instant::now(),
            zen_mode: false,
            command_palette: None,
            update_status: UpdateStatus::Idle,
            pending_update_installer: None,
            update_check_in_flight: false,
            startup_launch_prompt: show_startup_prompt,
        };
        if let Some(prompt) = &this.app_lock_prompt {
            window.focus(&prompt.focus, cx);
        }
        let asset_cb = this.asset_saved_callback(cx);
        let link_cb = this.wikilink_clicked_callback(cx);
        let sync_folder_opt = sync_cfg.sync_folder.clone();
        this.editor.update(cx, |e, _| {
            e.configure_assets(sync_folder_opt, default_notes_folder(), Some(asset_cb));
            e.configure_wikilinks(Some(link_cb));
        });
        this.load_journal_for_date(journal.selected_date, window, cx);

        if is_connected {
            let coord = this.sync_coordinator.clone();
            cx.spawn_in(window, async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { coord.launch_pull(&sync_cfg) })
                    .await;
                let _ = this.update_in(cx, |this, _window, cx| {
                    this.sync_in_flight = false;
                    match result {
                        Ok(report) => this.apply_sync_report(report, cx),
                        Err(err) => {
                            this.sync_status = SyncStatus::Error(err.to_string());
                            this.toast_message = Some(format!("GitHub launch sync failed: {err}"));
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }

        this.start_periodic_sync_loop(window, cx);
        this.start_idle_lock_loop(window, cx);
        this.start_update_install_loop(window, cx);
        this.start_reminder_loop(window, cx);
        this.maybe_notify_due_reminders();
        if startup_cfg.launch_on_startup
            && let Some(exe) = current_exe_path()
        {
            let _ = apply_startup_launch(true, &exe);
        }
        if startup_cfg.check_updates_on_startup {
            this.start_update_check(false, window, cx);
        }
        this
    }

    fn start_reminder_loop(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                let ok = this
                    .update_in(cx, |this, _window, cx| {
                        let cfg = cx.global::<Config>();
                        this.reminders = collect_reminders(
                            &this.workspace_index,
                            &cfg.daily_reminder,
                            Local::now().naive_local(),
                        );
                        this.maybe_notify_due_reminders();
                        cx.notify();
                    })
                    .is_ok();
                if !ok {
                    return;
                }
            }
        })
        .detach();
    }

    fn maybe_notify_due_reminders(&mut self) {
        let mut newly_due = Vec::new();
        for rem in &self.reminders {
            if rem.is_due
                && !self.dismissed_reminder_ids.contains(&rem.id)
                && !self.notified_reminder_ids.contains(&rem.id)
            {
                newly_due.push((rem.id.clone(), rem.title.clone(), rem.due_at_iso.clone()));
            }
        }
        for (id, title, due_at) in newly_due {
            self.notified_reminder_ids.insert(id);
            dispatch_windows_toast_notification(
                "FOLIO Reminder",
                &format!("{title} ({due_at})"),
            );
        }
    }

    fn start_update_install_loop(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(1))
                    .await;
                let ok = this
                    .update_in(cx, |this, window, cx| {
                        this.maybe_install_pending_update(window, cx);
                    })
                    .is_ok();
                if !ok {
                    return;
                }
            }
        })
        .detach();
    }

    fn start_update_check(&mut self, manual: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.update_check_in_flight {
            if manual {
                self.toast_message = Some("An update check is already running.".to_owned());
                cx.notify();
            }
            return;
        }
        if matches!(
            self.update_status,
            UpdateStatus::Downloading(_) | UpdateStatus::ReadyToInstall(_) | UpdateStatus::Installing(_)
        ) {
            if manual {
                self.toast_message = Some("An update is already in progress.".to_owned());
                cx.notify();
            }
            return;
        }
        self.update_check_in_flight = true;
        if manual {
            self.update_status = UpdateStatus::Checking;
            self.toast_message = None;
            cx.notify();
        }
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { check_windows_update(crate::app::updater::CURRENT_VERSION) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.update_check_in_flight = false;
                match result {
                    Err(err) => {
                        if manual {
                            this.update_status = UpdateStatus::Error(err.to_string());
                        }
                        cx.notify();
                    }
                    Ok(None) => {
                        if manual {
                            this.update_status = UpdateStatus::UpToDate;
                        }
                        cx.notify();
                    }
                    Ok(Some(info)) => {
                        let version = info.version.clone();
                        this.update_status = UpdateStatus::Downloading(version.clone());
                        cx.notify();
                        cx.spawn_in(window, async move |this, cx| {
                            let downloaded = cx
                                .background_executor()
                                .spawn(async move { download_windows_update(&info) })
                                .await;
                            let _ = this.update_in(cx, |this, _window, cx| {
                                match downloaded {
                                    Ok(downloaded) => {
                                        this.update_status =
                                            UpdateStatus::ReadyToInstall(version.clone());
                                        this.pending_update_installer = Some(downloaded.path);
                                    }
                                    Err(err) => {
                                        if manual {
                                            this.update_status =
                                                UpdateStatus::Error(err.to_string());
                                        } else {
                                            this.update_status = UpdateStatus::Idle;
                                        }
                                    }
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }
                }
            });
        })
        .detach();
    }

    fn maybe_install_pending_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(installer) = self.pending_update_installer.clone() else {
            return;
        };
        if self.app_lock_prompt.is_some()
            || self.settings_modal.is_some()
            || self.pending_modal.is_some()
            || self.command_palette.is_some()
            || self.mood_insights_modal.is_some()
            || self.memory_gallery_modal.is_some()
            || self.startup_launch_prompt
        {
            return;
        }
        if self.is_active_journal_empty_unkept(cx) {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            let _ = discard_empty_journal(&base, self.journal.selected_date);
            self.journal_note = None;
            self.journal_editor = None;
        } else {
            self.flush_active_journal_now(cx);
        }
        if self
            .journal_note
            .as_ref()
            .is_some_and(|n| n.read(cx).is_dirty())
        {
            return;
        }
        let dirty_savable_tabs: Vec<TabId> = self
            .workspace
            .read(cx)
            .tabs()
            .iter()
            .filter_map(|t| {
                let note = t.note.read(cx);
                let path = note.path.as_ref()?;
                let locked = std::fs::read_to_string(path)
                    .ok()
                    .as_deref()
                    .is_some_and(is_note_locked);
                (note.is_dirty() && !locked).then_some(t.id)
            })
            .collect();
        if !dirty_savable_tabs.is_empty() {
            for tab_id in dirty_savable_tabs {
                self.save_tab(tab_id, false, false, window, cx);
            }
            return;
        }
        if self.workspace.read(cx).first_dirty_tab(cx).is_some() {
            return;
        }
        let version = match &self.update_status {
            UpdateStatus::ReadyToInstall(version) => version.clone(),
            _ => "latest".to_owned(),
        };
        match launch_windows_installer(&installer) {
            Ok(()) => {
                self.pending_update_installer = None;
                self.update_status = UpdateStatus::Installing(version);
                self.allow_close = true;
                window.remove_window();
                cx.notify();
            }
            Err(err) => {
                self.pending_update_installer = None;
                self.update_status = UpdateStatus::Error(err);
                cx.notify();
            }
        }
    }

    fn answer_startup_prompt(&mut self, enable: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.startup_launch_prompt = false;
        let mut applied = enable;
        let mut err_msg = None;
        if let Some(exe) = current_exe_path() {
            if let Err(err) = apply_startup_launch(enable, &exe) {
                if enable {
                    applied = false;
                }
                err_msg = Some(err);
            }
        } else if enable {
            applied = false;
            err_msg = Some("Could not find the FOLIO executable path.".to_owned());
        }
        cx.update_global::<Config, _>(|cfg, _| {
            cfg.startup_prompt_answered = true;
            cfg.launch_on_startup = applied;
            cfg.persist();
        });
        if let Some(err) = err_msg {
            self.toast_message = Some(err);
        }
        self.focus_active_content(window, cx);
        cx.notify();
    }

    fn start_idle_lock_loop(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(10))
                    .await;
                let ok = this
                    .update_in(cx, |this, window, cx| {
                        let cfg = &cx.global::<Config>().app_lock;
                        if this.app_lock_prompt.is_none()
                            && cfg.enabled
                            && cfg.pin_hash_b64.is_some()
                            && cfg.idle_lock_minutes > 0
                            && this.last_activity.elapsed()
                                >= Duration::from_secs(u64::from(cfg.idle_lock_minutes) * 60)
                        {
                            this.engage_app_lock(window, cx);
                        }
                    })
                    .is_ok();
                if !ok {
                    return;
                }
            }
        })
        .detach();
    }

    fn engage_app_lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.temp_unlocked_notes.clear();
        self.locked_note_unlock.passphrase.clear();
        self.locked_note_unlock.error = None;
        self.settings_modal = None;
        let prompt = AppLockPromptState::new(cx);
        window.focus(&prompt.focus, cx);
        self.app_lock_prompt = Some(prompt);
        cx.notify();
    }

    fn submit_app_lock_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = &mut self.app_lock_prompt else {
            return;
        };
        let pin = prompt.pin_input.clone();
        let ok = verify_app_pin(&cx.global::<Config>().app_lock, &pin);
        if ok {
            self.app_lock_prompt = None;
            self.last_activity = Instant::now();
            self.focus_active_content(window, cx);
        } else {
            prompt.pin_input.clear();
            prompt.error = Some("Incorrect PIN".to_owned());
        }
        cx.notify();
    }

    fn active_locked_disk_note(&self, cx: &App) -> Option<(PathBuf, String, String)> {
        let path = if self.journals_active {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            journal_file_path(&base, self.journal.selected_date)
        } else {
            self.workspace
                .read(cx)
                .active_note()
                .and_then(|n| n.read(cx).path.clone())?
        };
        if !path.is_file() {
            return None;
        }
        let raw = std::fs::read_to_string(&path).ok()?;
        if !is_note_locked(&raw) {
            return None;
        }
        let canon = canonical_path_key(&path);
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Locked Note")
            .to_owned();
        Some((canon, title, raw))
    }

    fn unlock_active_note_with_passphrase(
        &mut self,
        permanent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((canon, _title, raw)) = self.active_locked_disk_note(cx) else {
            return;
        };
        let pass = self.locked_note_unlock.passphrase.clone();
        match unlock_note_markdown(&raw, &pass) {
            Ok(plain) => {
                self.locked_note_unlock.passphrase.clear();
                self.locked_note_unlock.error = None;
                if permanent {
                    self.temp_unlocked_notes.remove(&canon);
                    let _ = write_note(&canon, &plain, None, true);
                    self.mark_synced_save_if_needed(&canon, cx);
                    self.refresh_sidebar_entries(cx);
                    self.toast_message = Some("Note decrypted and saved to disk.".to_owned());
                } else {
                    self.temp_unlocked_notes.insert(canon.clone(), plain.clone());
                }
                if self.journals_active {
                    self.load_journal_for_date(self.journal.selected_date, window, cx);
                } else if let Some(note_entity) = self.workspace.read(cx).active_note().cloned() {
                    let mtime = std::fs::metadata(&canon).and_then(|m| m.modified()).ok();
                    note_entity.update(cx, |note, _| {
                        note.reload_from_disk(&plain, default_line_ending(), mtime);
                    });
                    self.sync_editor_to_active_tab(window, cx);
                }
                cx.notify();
            }
            Err(_) => {
                self.locked_note_unlock.error = Some("Incorrect passphrase".to_owned());
                cx.notify();
            }
        }
    }

    fn start_periodic_sync_loop(&self, window: &mut Window, cx: &mut Context<Self>) {
        let coord = self.sync_coordinator.clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let interval = this
                    .update(cx, |this, _| {
                        next_sync_interval(&this.sync_status).unwrap_or(PERIODIC_SYNC_INTERVAL)
                    })
                    .ok();
                let Some(wait) = interval else {
                    return;
                };
                cx.background_executor().timer(wait).await;

                let prep = this
                    .update(cx, |this, cx| {
                        let cfg = cx.global::<Config>().sync.clone();
                        if this.sync_in_flight || matches!(this.sync_status, SyncStatus::NotConnected)
                        {
                            None
                        } else {
                            this.sync_in_flight = true;
                            this.sync_status = SyncStatus::Syncing;
                            cx.notify();
                            Some(cfg)
                        }
                    })
                    .ok()
                    .flatten();

                let Some(sync_cfg) = prep else {
                    continue;
                };

                let c = coord.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move { c.periodic_sync_step(&sync_cfg) })
                    .await;

                let updated = this
                    .update_in(cx, |this, _window, cx| {
                        this.sync_in_flight = false;
                        match result {
                            Ok(Some(report)) => this.apply_sync_report(report, cx),
                            Ok(None) => {
                                this.sync_status = SyncStatus::NotConnected;
                                cx.notify();
                            }
                            Err(err) => {
                                this.sync_status = SyncStatus::Error(err.to_string());
                                cx.notify();
                            }
                        }
                    })
                    .is_ok();
                if !updated {
                    return;
                }
            }
        })
        .detach();
    }

    fn request_window_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.handle_window_should_close(window, cx) {
            self.allow_close = true;
            window.remove_window();
        }
    }

    fn handle_window_should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.allow_close {
            return true;
        }
        if self.is_active_journal_empty_unkept(cx) {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            let _ = discard_empty_journal(&base, self.journal.selected_date);
            self.journal_note = None;
            self.journal_editor = None;
        } else {
            self.flush_active_journal_now(cx);
        }
        if let Some((tab_id, title)) = self.workspace.read(cx).first_dirty_tab(cx) {
            self.pending_modal = Some(PendingModal::CloseDirtyTab {
                tab_id,
                title,
                close_window_after: true,
            });
            cx.notify();
            return false;
        }

        if self.close_sync_bypassed {
            return true;
        }

        let sync_cfg = cx.global::<Config>().sync.clone();
        let is_connected = sync_cfg.github_username.is_some()
            && !matches!(self.sync_status, SyncStatus::NotConnected)
            && self.sync_coordinator.has_stored_token();
        let has_pending = is_connected
            && sync_cfg
                .sync_folder
                .as_deref()
                .is_some_and(|dir| has_pending_sync(dir).unwrap_or(false));

        if has_pending {
            self.start_close_sync_flush(window, cx);
            return false;
        }

        true
    }

    fn start_close_sync_flush(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sync_cfg = cx.global::<Config>().sync.clone();
        self.pending_modal = Some(PendingModal::ClosingSync);
        self.sync_status = SyncStatus::Syncing;
        cx.notify();

        let coord = self.sync_coordinator.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(coord.flush_pending_before_close(&sync_cfg));
                    });
                    match rx.recv_timeout(Duration::from_secs(8)) {
                        Ok(res) => res,
                        Err(_) => Ok(false),
                    }
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                if !matches!(this.pending_modal, Some(PendingModal::ClosingSync)) {
                    return;
                }
                match result {
                    Ok(true) => {
                        this.pending_modal = None;
                        this.sync_status = SyncStatus::Synced;
                        this.allow_close = true;
                        window.remove_window();
                    }
                    Ok(false) => {
                        this.sync_status = SyncStatus::OfflinePending;
                        this.pending_modal = Some(PendingModal::CloseOfflinePrompt {
                            reason: "No internet connection (or GitHub timed out). Your changes are saved locally.".to_owned(),
                        });
                        cx.notify();
                    }
                    Err(err) => {
                        this.sync_status = SyncStatus::Error(err.to_string());
                        this.pending_modal = Some(PendingModal::CloseOfflinePrompt {
                            reason: format!("Sync before close failed: {err}"),
                        });
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn sync_editor_to_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.journals_active = false;
        let active_note = self.workspace.read(cx).active_note().cloned();
        if let Some(note) = active_note {
            self.editor.update(cx, |ed, cx| {
                ed.set_note(note, window, cx);
            });
            window.focus(&self.editor.focus_handle(cx), cx);
        }
        self.refresh_active_properties_context(cx);
        cx.notify();
    }

    fn focus_active_content(&self, window: &mut Window, cx: &mut App) {
        if self.journals_active {
            if let Some(ed) = &self.journal_editor {
                window.focus(&ed.focus_handle(cx), cx);
            } else {
                window.focus(&self.root_focus, cx);
            }
        } else {
            window.focus(&self.editor.focus_handle(cx), cx);
        }
    }

    fn is_active_journal_empty_unkept(&self, cx: &App) -> bool {
        if self.journal_explicitly_kept {
            return false;
        }
        let Some(note_entity) = &self.journal_note else {
            return false;
        };
        let body = note_entity.read(cx).buffer().export_text();
        is_journal_content_empty(self.journal.selected_date, &body, self.journal_mood)
    }

    fn write_active_journal_file(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some(note_entity) = self.journal_note.clone() else {
            return;
        };
        let (is_dirty, path_opt, body) = {
            let note = note_entity.read(cx);
            (
                note.is_dirty(),
                note.path.clone(),
                note.buffer().export_text(),
            )
        };
        let Some(path) = path_opt else {
            return;
        };
        if std::fs::read_to_string(&path)
            .ok()
            .as_deref()
            .is_some_and(is_note_locked)
        {
            return;
        }
        if !force && !is_dirty {
            return;
        }
        let existing_raw = std::fs::read_to_string(&path).ok();
        let full_text =
            compose_journal_preserving_metadata(existing_raw.as_deref(), &body, self.journal_mood);
        if let Ok(new_mtime) = write_note(&path, &full_text, None, true) {
            self.record_history_for_path(&path, &full_text, cx);
            note_entity.update(cx, |note, cx| {
                note.mark_saved(path.clone(), new_mtime);
                cx.notify();
            });
            self.mark_synced_save_if_needed(&path, cx);
            self.refresh_active_properties_context(cx);
        }
    }

    fn active_note_metadata(&self, cx: &App) -> NoteMetadata {
        if self.journals_active {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            let path = journal_file_path(&base, self.journal.selected_date);
            let mut meta = std::fs::read_to_string(&path)
                .ok()
                .map(|raw| split_note_metadata(&raw).0)
                .unwrap_or_default();
            meta.mood = self.journal_mood.or(meta.mood);
            meta
        } else {
            self.workspace
                .read(cx)
                .active_note()
                .map(|n| split_note_metadata(&n.read(cx).buffer().text()).0)
                .unwrap_or_default()
        }
    }

    fn patch_active_note_metadata(
        &mut self,
        patch: &NoteMetadataPatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.journals_active {
            if self.journal_note.is_none() {
                self.create_active_journal(window, cx);
            }
            let base = journal_base_folder(&cx.global::<Config>().sync);
            let path = journal_file_path(&base, self.journal.selected_date);
            let raw = std::fs::read_to_string(&path).unwrap_or_default();
            let updated = apply_note_metadata_patch(&raw, patch);
            if let Ok(new_mtime) = write_note(&path, &updated, None, true) {
                self.record_history_for_path(&path, &updated, cx);
                if let Some(j_note) = self.journal_note.clone() {
                    j_note.update(cx, |note, cx| {
                        note.mark_saved(path.clone(), new_mtime);
                        cx.notify();
                    });
                }
                self.journal_mood = split_note_metadata(&updated).0.mood;
                self.mark_synced_save_if_needed(&path, cx);
                self.refresh_sidebar_entries(cx);
                cx.notify();
            }
        } else if let Some(note_entity) = self.workspace.read(cx).active_note().cloned() {
            let (raw, was_dirty, path_opt) = {
                let n = note_entity.read(cx);
                (n.buffer().text(), n.is_dirty(), n.path.clone())
            };
            let updated = apply_note_metadata_patch(&raw, patch);
            note_entity.update(cx, |note, cx| {
                note.mutate_buffer(|buf| {
                    let cur = buf.cursor_offset();
                    let len = buf.len_bytes();
                    buf.replace_range(Some(0..len), &updated);
                    buf.move_to(cur.min(updated.len()));
                });
                cx.notify();
            });
            if !was_dirty
                && let Some(path) = path_opt
                && let Ok(new_mtime) = write_note(&path, &updated, None, true)
            {
                note_entity.update(cx, |note, cx| {
                    note.mark_saved(path.clone(), new_mtime);
                    cx.notify();
                });
                self.mark_synced_save_if_needed(&path, cx);
            }
            self.refresh_sidebar_entries(cx);
            cx.notify();
        }
    }

    fn commit_drawer_field(
        &mut self,
        field: DrawerField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let patch = match field {
            DrawerField::Tag => {
                let val = std::mem::take(&mut self.properties.tag_input);
                if val.trim().is_empty() {
                    None
                } else {
                    Some(NoteMetadataPatch {
                        add_tag: Some(val),
                        ..Default::default()
                    })
                }
            }
            DrawerField::Weather => {
                let val = self.properties.weather_input.trim().to_owned();
                self.properties.active_field = None;
                Some(NoteMetadataPatch {
                    weather: Some((!val.is_empty()).then_some(val)),
                    ..Default::default()
                })
            }
            DrawerField::Location => {
                let val = self.properties.location_input.trim().to_owned();
                self.properties.active_field = None;
                Some(NoteMetadataPatch {
                    location: Some((!val.is_empty()).then_some(val)),
                    ..Default::default()
                })
            }
            DrawerField::Reminder => {
                let val = self.properties.reminder_input.trim().to_owned();
                self.properties.active_field = None;
                Some(NoteMetadataPatch {
                    reminder: Some((!val.is_empty()).then_some(val)),
                    ..Default::default()
                })
            }
        };
        if let Some(p) = patch {
            self.patch_active_note_metadata(&p, window, cx);
        }
        cx.notify();
    }

    fn flush_active_journal_now(&mut self, cx: &mut Context<Self>) {
        self.write_active_journal_file(false, cx);
    }

    fn on_journal_note_changed(&mut self, cx: &mut Context<Self>) {
        let is_dirty = self
            .journal_note
            .as_ref()
            .is_some_and(|n| n.read(cx).is_dirty());
        if !is_dirty || self.is_active_journal_empty_unkept(cx) {
            return;
        }
        self.journal_autosave_gen += 1;
        let expected_gen = self.journal_autosave_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1500))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.journal_autosave_gen == expected_gen {
                    this.flush_active_journal_now(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn request_journal_date(
        &mut self,
        target_date: NaiveDate,
        target_week_anchor: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if target_date != self.journal.selected_date && self.is_active_journal_empty_unkept(cx) {
            self.pending_modal = Some(PendingModal::EmptyJournalPrompt {
                target_date,
                target_week_anchor,
            });
            cx.notify();
            return;
        }
        self.journal.week_anchor = target_week_anchor;
        self.journal.fav_picker_open = false;
        self.load_journal_for_date(target_date, window, cx);
    }

    fn load_journal_for_date(
        &mut self,
        date: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.journal.selected_date != date {
            self.flush_active_journal_now(cx);
        }
        self.journal.selected_date = date;
        self.journal.fav_picker_open = false;
        self.journal_explicitly_kept = false;
        let base_folder = journal_base_folder(&cx.global::<Config>().sync);
        let path = journal_file_path(&base_folder, date);

        if path.is_file()
            && let Ok(loaded) = read_note(&path)
            && !is_disk_journal_empty(&loaded.raw_text)
        {
            let canon = canonical_path_key(&path);
            let effective_raw = if is_note_locked(&loaded.raw_text) {
                self.temp_unlocked_notes
                    .get(&canon)
                    .cloned()
                    .unwrap_or_else(|| "🔒 Locked journal\n".to_owned())
            } else {
                loaded.raw_text.clone()
            };
            let (mood, clean_body) = split_journal_content(&effective_raw);
            self.journal_mood = mood;
            let entity = cx.new(|_| {
                Note::from_loaded(
                    NoteId(10_000),
                    loaded.path,
                    &clean_body,
                    default_line_ending(),
                    loaded.mtime,
                )
            });

            let sub = cx.observe(&entity, |this, _, cx| {
                this.on_journal_note_changed(cx);
            });
            self._journal_observation = Some(sub);
            if let Some(ed) = &self.journal_editor {
                let sf = cx.global::<Config>().sync.sync_folder.clone();
                let asset_cb = self.asset_saved_callback(cx);
                let link_cb = self.wikilink_clicked_callback(cx);
                ed.update(cx, |e, cx| {
                    e.configure_assets(sf, default_notes_folder(), Some(asset_cb));
                    e.configure_wikilinks(Some(link_cb));
                    e.set_note(entity.clone(), window, cx);
                });
            } else {
                let sf = cx.global::<Config>().sync.sync_folder.clone();
                let asset_cb = self.asset_saved_callback(cx);
                let link_cb = self.wikilink_clicked_callback(cx);
                self.journal_editor = Some(cx.new(|cx| {
                    let mut ed = EditorView::new(entity.clone(), cx);
                    ed.configure_assets(sf, default_notes_folder(), Some(asset_cb));
                    ed.configure_wikilinks(Some(link_cb));
                    ed
                }));
            }
            if self.journals_active
                && let Some(ed) = &self.journal_editor
            {
                window.focus(&ed.focus_handle(cx), cx);
            }
            self.journal_note = Some(entity);
            self.refresh_active_properties_context(cx);
            cx.notify();
            return;
        }

        self._journal_observation = None;
        self.journal_mood = None;
        self.journal_note = None;
        self.journal_editor = None;
        self.refresh_active_properties_context(cx);
        if self.journals_active {
            window.focus(&self.root_focus, cx);
        }
        cx.notify();
    }

    fn epoch_secs_now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn rel_path_in_base(&self, path: &Path, cx: &App) -> Option<(PathBuf, String)> {
        let base = journal_base_folder(&cx.global::<Config>().sync);
        let canon_base = canonical_path_key(&base);
        let canon_target = canonical_path_key(path);
        let rel = canon_target.strip_prefix(&canon_base).ok()?;
        Some((base, rel.to_string_lossy().replace('\\', "/")))
    }

    fn record_history_for_path(&self, path: &Path, contents: &str, cx: &App) {
        if let Some((base, rel)) = self.rel_path_in_base(path, cx) {
            let _ = record_revision(&base, &rel, contents, Self::epoch_secs_now());
        }
    }

    fn refresh_active_properties_context(&mut self, cx: &App) {
        let (path_opt, current_text) = if self.journals_active {
            if let Some(note) = &self.journal_note {
                let n = note.read(cx);
                let raw = n.path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
                let body = n.buffer().export_text();
                let composed =
                    compose_journal_preserving_metadata(raw.as_deref(), &body, self.journal_mood);
                (n.path.clone(), composed)
            } else {
                (None, String::new())
            }
        } else if let Some(note) = self.workspace.read(cx).active_note() {
            let n = note.read(cx);
            (n.path.clone(), n.buffer().text())
        } else {
            (None, String::new())
        };

        let Some(path) = path_opt else {
            self.properties.revisions.clear();
            self.properties.selected_revision_id = None;
            self.properties.diff_hunks.clear();
            self.properties.outbound_links.clear();
            self.properties.backlinks.clear();
            return;
        };

        if let Some((base, rel)) = self.rel_path_in_base(&path, cx) {
            let revs = list_revisions(&base, &rel).unwrap_or_default();
            let valid_sel = self
                .properties
                .selected_revision_id
                .as_ref()
                .filter(|sel| revs.iter().any(|r| &r.rev_id == *sel))
                .cloned();
            self.properties.diff_hunks = match &valid_sel {
                Some(rev_id) => read_revision(&base, &rel, rev_id)
                    .map(|old| diff_revisions(&old, &current_text))
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            self.properties.selected_revision_id = valid_sel;
            self.properties.revisions = revs;
            self.properties.outbound_links = self.workspace_index.outbound_links(&rel);
            self.properties.backlinks = self.workspace_index.backlinks_for(&rel);
        } else {
            self.properties.revisions.clear();
            self.properties.selected_revision_id = None;
            self.properties.diff_hunks.clear();
            self.properties.outbound_links.clear();
            self.properties.backlinks.clear();
        }
    }

    fn wikilink_clicked_callback(&self, cx: &mut Context<Self>) -> WikiLinkCallback {
        let view = cx.entity().downgrade();
        Arc::new(move |target, window, cx| {
            let _ = view.update(cx, |this, cx| {
                this.open_linked_note_by_target(&target, window, cx);
            });
        })
    }

    fn open_linked_note_by_target(
        &mut self,
        target: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let resolved_rel = resolve_wikilink_target(&self.workspace_index, target);
        if let Some(rel) = resolved_rel {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            self.open_card_path(base.join(rel), window, cx);
        } else {
            self.toast_message = Some(format!("Note `{target}` not found in workspace."));
            cx.notify();
        }
    }

    fn open_mood_insights_modal(
        &mut self,
        window_days: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.refresh_sidebar_entries(cx);
        let report = compute_mood_insights(&self.workspace_index, Local::now().date_naive(), window_days);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.mood_insights_modal = Some(MoodInsightsModalState {
            window_days,
            report,
            focus,
        });
        cx.notify();
    }

    fn open_memory_gallery_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_sidebar_entries(cx);
        let base = journal_base_folder(&cx.global::<Config>().sync);
        let items = scan_memory_gallery(&base, &self.workspace_index);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.memory_gallery_modal = Some(MemoryGalleryModalState {
            filter: String::new(),
            items,
            lightbox_index: None,
            context_menu: None,
            focus,
        });
        cx.notify();
    }

    fn copy_gallery_image_to_clipboard(&mut self, item: &MemoryGalleryItem, cx: &mut Context<Self>) {
        match std::fs::read(&item.image_path) {
            Ok(bytes) => {
                let format = image_format_for_path(&item.image_path);
                let img = Image::from_bytes(format, bytes);
                cx.write_to_clipboard(ClipboardItem {
                    entries: vec![ClipboardEntry::Image(img)],
                });
                self.toast_message =
                    Some("Image copied to clipboard — paste anywhere to share.".to_owned());
            }
            Err(err) => {
                self.toast_message = Some(format!("Failed to read image: {err}"));
            }
        }
        cx.notify();
    }

    fn save_gallery_image_as(&mut self, item: MemoryGalleryItem, cx: &mut Context<Self>) {
        let default_dir = item
            .image_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| journal_base_folder(&cx.global::<Config>().sync));
        let filename = item
            .image_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("memory.png")
            .to_owned();
        let src_path = item.image_path;
        let rx = cx.prompt_for_new_path(&default_dir, Some(&filename));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(dest))) = rx.await {
                let msg = match std::fs::copy(&src_path, &dest) {
                    Ok(_) => format!("Saved image to {}", dest.display()),
                    Err(err) => format!("Failed to save image: {err}"),
                };
                let _ = this.update(cx, |this, cx| {
                    this.toast_message = Some(msg);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn reveal_gallery_image(&mut self, item: &MemoryGalleryItem, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{}", item.image_path.display()))
                .spawn();
            self.toast_message = Some(format!("Revealed {}", item.image_path.display()));
            cx.notify();
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(parent) = item.image_path.parent() {
                self.toast_message = Some(format!("Image location: {}", parent.display()));
                cx.notify();
            }
        }
    }

    fn export_active_note(
        &mut self,
        format: ExportFormat,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let base = journal_base_folder(&cx.global::<Config>().sync);
        let (title, raw, path_opt, default_dir, suggested_stem) = if self.journals_active {
            let iso = self.journal.selected_date.format("%Y-%m-%d").to_string();
            let p = journal_file_path(&base, self.journal.selected_date);
            let raw = if let Some(n) = &self.journal_note {
                let body = n.read(cx).buffer().export_text();
                let disk_raw = std::fs::read_to_string(&p).ok();
                compose_journal_preserving_metadata(disk_raw.as_deref(), &body, self.journal_mood)
            } else {
                std::fs::read_to_string(&p).unwrap_or_default()
            };
            (iso.clone(), raw, Some(p), base.clone(), iso)
        } else if let Some(note_entity) = self.workspace.read(cx).active_note() {
            let n = note_entity.read(cx);
            let dir = n
                .path
                .as_ref()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| base.clone());
            let stem = n
                .path
                .as_ref()
                .and_then(|p| p.file_stem().and_then(|s| s.to_str()))
                .unwrap_or("note")
                .to_owned();
            (n.title.clone(), n.buffer().export_text(), n.path.clone(), dir, stem)
        } else {
            return;
        };

        let ext = match format {
            ExportFormat::Markdown => "md",
            ExportFormat::Html => "html",
            ExportFormat::Zip => "zip",
        };
        let rx = cx.prompt_for_new_path(&default_dir, Some(&format!("{suggested_stem}.{ext}")));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(dest))) = rx.await {
                let res: Result<String, String> = match format {
                    ExportFormat::Markdown => std::fs::write(&dest, export_note_markdown(&raw))
                        .map(|_| format!("Exported Markdown to {}", dest.display()))
                        .map_err(|e| e.to_string()),
                    ExportFormat::Html => std::fs::write(&dest, export_note_html(&raw, &title))
                        .map(|_| format!("Exported HTML to {}", dest.display()))
                        .map_err(|e| e.to_string()),
                    ExportFormat::Zip => {
                        let filter = path_opt.map(|p| vec![p]);
                        export_notes_zip(&base, filter.as_deref(), true)
                            .and_then(|(bytes, stats)| {
                                std::fs::write(&dest, bytes)?;
                                Ok(format!(
                                    "Exported {} note(s) + {} asset(s) to {}",
                                    stats.notes_exported,
                                    stats.assets_bundled,
                                    dest.display()
                                ))
                            })
                            .map_err(|e| e.to_string())
                    }
                };
                let _ = this.update(cx, |this, cx| {
                    this.toast_message = Some(match res {
                        Ok(msg) | Err(msg) => msg,
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn export_workspace_backup_zip(&mut self, cx: &mut Context<Self>) {
        let base = journal_base_folder(&cx.global::<Config>().sync);
        let suggested = format!("folio-backup-{}.zip", Local::now().format("%Y-%m-%d"));
        let rx = cx.prompt_for_new_path(&base, Some(&suggested));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(dest))) = rx.await {
                let msg = match export_notes_zip(&base, None, true)
                    .and_then(|(bytes, stats)| {
                        std::fs::write(&dest, bytes)?;
                        Ok(format!(
                            "Backed up {} note(s) + {} asset(s) to {}",
                            stats.notes_exported,
                            stats.assets_bundled,
                            dest.display()
                        ))
                    }) {
                    Ok(m) => m,
                    Err(e) => e.to_string(),
                };
                let _ = this.update(cx, |this, cx| {
                    this.toast_message = Some(msg);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn move_active_note_to_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target_path = if self.journals_active {
            self.journal_note.as_ref().and_then(|n| n.read(cx).path.clone())
        } else {
            self.workspace
                .read(cx)
                .active_note()
                .and_then(|n| n.read(cx).path.clone())
        };
        let Some(path) = target_path else {
            return;
        };
        let Some((base, rel)) = self.rel_path_in_base(&path, cx) else {
            self.toast_message = Some("Only notes inside SyncFolder can be moved to Trash.".to_owned());
            cx.notify();
            return;
        };
        match move_to_trash(&base, &rel, Self::epoch_secs_now()) {
            Ok(item) => {
                if self.journals_active {
                    self._journal_observation = None;
                    self.journal_mood = None;
                    self.journal_note = None;
                    self.journal_editor = None;
                } else if let Some(tab_id) = self.workspace.read(cx).active_tab_id() {
                    self.force_close_tab(tab_id, false, window, cx);
                }
                self.refresh_sidebar_entries(cx);
                self.refresh_active_properties_context(cx);
                self.toast_message = Some(format!("Moved \"{}\" to Trash.", item.title));
                cx.notify();
            }
            Err(err) => {
                self.toast_message = Some(err.to_string());
                cx.notify();
            }
        }
    }

    fn asset_saved_callback(&self, cx: &mut Context<Self>) -> AssetSavedCallback {
        let view = cx.entity().downgrade();
        Arc::new(move |disk_path, _window, cx| {
            let _ = view.update(cx, |this, cx| {
                this.mark_synced_save_if_needed(&disk_path, cx);
            });
        })
    }

    fn active_editor_entity(&self) -> Option<Entity<EditorView>> {
        if self.journals_active {
            self.journal_editor.clone()
        } else {
            Some(self.editor.clone())
        }
    }

    fn insert_image_via_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.journals_active && self.journal_note.is_none() {
            self.create_active_journal(window, cx);
        }
        let Some(editor_entity) = self.active_editor_entity() else {
            return;
        };
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select a Memory Image (.png, .jpg, .webp, .gif)".into()),
        });
        let view = cx.entity().downgrade();
        cx.spawn_in(window, async move |_this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = cx.update(|window, cx| {
                    if !is_supported_image_path(&path) {
                        let _ = view.update(cx, |this, cx| {
                            this.toast_message = Some(
                                "Unsupported file; please pick a PNG, JPG, WebP, or GIF image."
                                    .to_owned(),
                            );
                            cx.notify();
                        });
                        return;
                    }
                    let res = editor_entity.update(cx, |ed, cx| {
                        ed.insert_image_from_path(&path, window, cx)
                    });
                    if let Err(err) = res {
                        let _ = view.update(cx, |this, cx| {
                            this.toast_message = Some(err);
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    fn create_active_journal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base_folder = journal_base_folder(&cx.global::<Config>().sync);
        let date = self.journal.selected_date;
        match create_daily_journal(&base_folder, date) {
            Ok(_) => {
                self.load_journal_for_date(date, window, cx);
                self.refresh_sidebar_entries(cx);
            }
            Err(err) => {
                self.toast_message = Some(err.to_string());
                cx.notify();
            }
        }
    }

    fn open_journals_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.journals_active = true;
        self.note_list.filter.scope = NoteListScope::Journals;
        let selected = self.journal.selected_date;
        self.note_list.heatmap_year = selected.year();
        self.note_list.heatmap_month = selected.month();
        self.load_journal_for_date(selected, window, cx);
    }

    fn set_journal_mood(&mut self, score: u8, window: &mut Window, cx: &mut Context<Self>) {
        if self.journal_note.is_none() {
            self.create_active_journal(window, cx);
        }
        if self.journal_note.is_none() {
            return;
        }
        self.journal_mood = if self.journal_mood == Some(score) {
            None
        } else {
            Some(score)
        };
        self.write_active_journal_file(true, cx);
        self.refresh_sidebar_entries(cx);
        cx.notify();
    }

    fn select_tab(&mut self, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.update(cx, |ws, _| ws.set_active_tab(tab_id));
        self.sync_editor_to_active_tab(window, cx);
    }

    fn request_close_tab(&mut self, tab_id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        let dirty_title = self
            .workspace
            .read(cx)
            .note_for_tab(tab_id)
            .and_then(|n| {
                let note = n.read(cx);
                note.is_dirty().then(|| note.title.clone())
            });

        if let Some(title) = dirty_title {
            self.pending_modal = Some(PendingModal::CloseDirtyTab {
                tab_id,
                title,
                close_window_after: false,
            });
            cx.notify();
        } else {
            self.force_close_tab(tab_id, false, window, cx);
        }
    }

    fn force_close_tab(
        &mut self,
        tab_id: TabId,
        close_window_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let discarded = self.workspace.read(cx).note_for_tab(tab_id).and_then(|n| {
            let note = n.read(cx);
            note.is_dirty()
                .then(|| (note.buffer().export_text(), note.path.clone()))
        });
        self.workspace.update(cx, |ws, cx| {
            ws.close_tab(tab_id, cx);
        });
        if let Some((raw, path)) = discarded {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            if delete_unreferenced_assets_for_markdowns(&base, &[(raw, path)]) > 0 {
                self.refresh_sidebar_entries(cx);
            }
        }
        if close_window_after {
            self.request_window_close(window, cx);
            return;
        }
        if self.workspace.read(cx).tabs().is_empty() {
            self.open_journals_view(window, cx);
        } else {
            self.sync_editor_to_active_tab(window, cx);
        }
    }

    fn on_new_note(&mut self, _: &NewNote, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.update(cx, |ws, cx| {
            ws.new_scratch(cx);
        });
        self.sync_editor_to_active_tab(window, cx);
    }

    fn on_open_note(&mut self, _: &OpenNote, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let bg = cx.background_executor().clone();
            let loaded_results = bg
                .spawn(async move {
                    paths
                        .into_iter()
                        .map(|p| read_note(&p))
                        .collect::<Vec<_>>()
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                for res in loaded_results {
                    match res {
                        Ok(loaded) => {
                            this.workspace.update(cx, |ws, cx| {
                                ws.open_loaded(loaded, cx);
                            });
                        }
                        Err(err) => {
                            this.toast_message = Some(err.to_string());
                        }
                    }
                }
                this.sync_editor_to_active_tab(window, cx);
            });
        })
        .detach();
    }

    fn on_save_note(&mut self, _: &SaveNote, window: &mut Window, cx: &mut Context<Self>) {
        if self.journals_active {
            self.flush_active_journal_now(cx);
            cx.notify();
            return;
        }
        let Some(tab_id) = self.workspace.read(cx).active_tab_id() else {
            return;
        };
        self.save_tab(tab_id, false, false, window, cx);
    }

    fn on_save_note_as(&mut self, _: &SaveNoteAs, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab_id) = self.workspace.read(cx).active_tab_id() else {
            return;
        };
        self.prompt_save_as(tab_id, false, window, cx);
    }

    fn save_tab(
        &mut self,
        tab_id: TabId,
        force_overwrite: bool,
        close_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note_entity) = self.workspace.read(cx).note_for_tab(tab_id).cloned() else {
            return;
        };
        let (path_opt, mtime, contents) = {
            let note = note_entity.read(cx);
            (
                note.path.clone(),
                note.last_saved_mtime,
                note.buffer().export_text(),
            )
        };
        let Some(path) = path_opt else {
            self.prompt_save_as(tab_id, close_after, window, cx);
            return;
        };
        if std::fs::read_to_string(&path)
            .ok()
            .as_deref()
            .is_some_and(is_note_locked)
        {
            self.toast_message = Some("Decrypt note permanently before saving changes to disk.".to_owned());
            cx.notify();
            return;
        }

        let sync_folder = cx.global::<Config>().sync.sync_folder.clone();
        let fallback_folder = default_notes_folder();
        cx.spawn_in(window, async move |this, cx| {
            let path_for_io = path.clone();
            let original_contents = contents.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let migrated = if let Some(sf) = &sync_folder {
                        migrate_note_assets_to_sync_folder(
                            &contents,
                            &path_for_io,
                            sf,
                            &fallback_folder,
                        )?
                    } else {
                        MigratedNoteAssets {
                            markdown: contents,
                            migrated_paths: Vec::new(),
                        }
                    };
                    let new_mtime =
                        write_note(&path_for_io, &migrated.markdown, mtime, force_overwrite)?;
                    Ok::<_, StorageError>((new_mtime, migrated))
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok((new_mtime, migrated)) => {
                    let saved_text = if migrated.markdown != original_contents {
                        note_entity.update(cx, |note, _| {
                            note.mutate_buffer(|buf| {
                                let cur = buf.cursor_offset();
                                let len = buf.len_bytes();
                                buf.replace_range(Some(0..len), &migrated.markdown);
                                buf.move_to(cur.min(migrated.markdown.len()));
                            });
                        });
                        migrated.markdown
                    } else {
                        original_contents
                    };
                    this.record_history_for_path(&path, &saved_text, cx);
                    note_entity.update(cx, |note, cx| {
                        note.mark_saved(path.clone(), new_mtime);
                        cx.notify();
                    });
                    this.mark_synced_save_if_needed(&path, cx);
                    this.refresh_active_properties_context(cx);
                    if close_after {
                        this.force_close_tab(tab_id, true, window, cx);
                    } else {
                        cx.notify();
                    }
                }
                Err(StorageError::ModifiedOnDisk(conflict_path)) => {
                    this.pending_modal = Some(PendingModal::OverwriteModified {
                        tab_id,
                        path: conflict_path,
                    });
                    cx.notify();
                }
                Err(err) => {
                    this.toast_message = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn prompt_save_as(
        &mut self,
        tab_id: TabId,
        close_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(note_entity) = self.workspace.read(cx).note_for_tab(tab_id).cloned() else {
            return;
        };
        let (start_dir, suggested, contents) = {
            let note = note_entity.read(cx);
            let default_sync_dir = cx
                .global::<Config>()
                .sync
                .sync_folder
                .clone()
                .filter(|_| !matches!(self.sync_status, SyncStatus::NotConnected));
            let dir = note
                .path
                .as_ref()
                .and_then(|p| p.parent().map(ToOwned::to_owned))
                .or(default_sync_dir)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            (dir, note.title.clone(), note.buffer().export_text())
        };

        let sync_folder = cx.global::<Config>().sync.sync_folder.clone();
        let fallback_folder = default_notes_folder();
        let rx = cx.prompt_for_new_path(&start_dir, Some(&suggested));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(raw_chosen_path))) = rx.await else {
                return;
            };
            let chosen_path = ensure_markdown_extension(raw_chosen_path);
            let io_path = chosen_path.clone();
            let original_contents = contents.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let migrated = if let Some(sf) = &sync_folder {
                        migrate_note_assets_to_sync_folder(
                            &contents,
                            &io_path,
                            sf,
                            &fallback_folder,
                        )?
                    } else {
                        MigratedNoteAssets {
                            markdown: contents,
                            migrated_paths: Vec::new(),
                        }
                    };
                    let new_mtime = write_note(&io_path, &migrated.markdown, None, true)?;
                    Ok::<_, StorageError>((new_mtime, migrated))
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok((new_mtime, migrated)) => {
                    let old_path = note_entity.read(cx).path.clone();
                    if migrated.markdown != original_contents {
                        note_entity.update(cx, |note, _| {
                            note.mutate_buffer(|buf| {
                                let cur = buf.cursor_offset();
                                let len = buf.len_bytes();
                                buf.replace_range(Some(0..len), &migrated.markdown);
                                buf.move_to(cur.min(migrated.markdown.len()));
                            });
                        });
                    }
                    note_entity.update(cx, |note, cx| {
                        note.mark_saved(chosen_path.clone(), new_mtime);
                        cx.notify();
                    });
                    this.workspace.update(cx, |ws, _| {
                        ws.record_saved_path(&note_entity, old_path, &chosen_path);
                    });
                    this.mark_synced_save_if_needed(&chosen_path, cx);
                    if close_after {
                        this.force_close_tab(tab_id, true, window, cx);
                    } else {
                        cx.notify();
                    }
                }
                Err(err) => {
                    this.toast_message = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn on_toggle_theme(&mut self, _: &ToggleTheme, _window: &mut Window, cx: &mut Context<Self>) {
        let next_dark = !cx.global::<Theme>().is_dark;
        let updated_cfg = cx.update_global::<Config, _>(|cfg, _| {
            cfg.dark_mode = next_dark;
            cfg.persist();
            cfg.0.clone()
        });
        cx.set_global(Theme::with_config(&updated_cfg));
        cx.notify();
    }

    fn refresh_sidebar_entries(&mut self, cx: &App) {
        let cfg = cx.global::<Config>();
        let base = journal_base_folder(&cfg.sync);
        let _ = purge_all_expired_history(&base, Self::epoch_secs_now(), HISTORY_RETENTION_DAYS);
        self.sidebar_scan = scan_sync_folder_contents(&base);
        self.workspace_index = WorkspaceIndex::scan(&base, &cfg.favorite_categories);
        self.trash_items = list_trash(&base).unwrap_or_default();
        self.reminders = collect_reminders(
            &self.workspace_index,
            &cfg.daily_reminder,
            Local::now().naive_local(),
        );
        self.maybe_notify_due_reminders();
        let _ = self.workspace_index.save_cache(&app_index_cache_path());
    }

    fn commit_sidebar_inline_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.sidebar.inline_input_mode.take() else {
            return;
        };
        let input = std::mem::take(&mut self.sidebar.inline_input_text);
        let base = journal_base_folder(&cx.global::<Config>().sync);
        match mode {
            SidebarInlineInput::NewCategory => {
                let mut created = false;
                cx.update_global::<Config, _>(|cfg, _| {
                    created = create_favorite_category(&mut cfg.favorite_categories, &input);
                    if created {
                        cfg.persist();
                    }
                });
                if !created {
                    self.toast_message = Some("Category name empty or already exists.".to_owned());
                }
            }
            SidebarInlineInput::NewFolder => {
                match create_folder_in_sync(&base, &input) {
                    Ok(_) => self.refresh_sidebar_entries(cx),
                    Err(err) => self.toast_message = Some(err.to_string()),
                }
            }
            SidebarInlineInput::NewNoteInFolder(folder_opt) => {
                let target_dir = match folder_opt {
                    Some(rel) => base.join(rel),
                    None => base,
                };
                match create_regular_note_in_folder(&target_dir, &input) {
                    Ok(loaded) => {
                        let saved_path = loaded.path.clone();
                        self.workspace.update(cx, |ws, cx| {
                            ws.open_loaded(loaded, cx);
                        });
                        self.sync_editor_to_active_tab(window, cx);
                        self.mark_synced_save_if_needed(&saved_path, cx);
                        self.refresh_sidebar_entries(cx);
                    }
                    Err(err) => self.toast_message = Some(err.to_string()),
                }
            }
        }
        self.focus_active_content(window, cx);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.is_open = !self.sidebar.is_open;
        if self.sidebar.is_open {
            self.refresh_sidebar_entries(cx);
        } else {
            self.sidebar.search_active = false;
            self.focus_active_content(window, cx);
        }
        cx.notify();
    }

    fn open_card_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let base = journal_base_folder(&cx.global::<Config>().sync);
        let journals_dir = canonical_path_key(&base.join("journals"));
        let canon = canonical_path_key(&path);
        if canon.parent().is_some_and(|p| canonical_path_key(p) == journals_dir)
            && let Some(stem) = canon.file_stem().and_then(|s| s.to_str())
            && let Ok(date) = NaiveDate::parse_from_str(stem, "%Y-%m-%d")
        {
            self.journals_active = true;
            self.note_list.filter.scope = NoteListScope::Journals;
            self.note_list.heatmap_year = date.year();
            self.note_list.heatmap_month = date.month();
            self.request_journal_date(date, date, window, cx);
            return;
        }
        self.open_note_from_path(canon, window, cx);
    }

    fn open_note_from_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab_id) = self.workspace.update(cx, |ws, _| ws.focus_existing_path(&path)) {
            let _ = tab_id;
            self.sync_editor_to_active_tab(window, cx);
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { read_note(&path) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(mut loaded) => {
                    if is_note_locked(&loaded.raw_text) {
                        let canon = canonical_path_key(&loaded.path);
                        loaded.raw_text = this
                            .temp_unlocked_notes
                            .get(&canon)
                            .cloned()
                            .unwrap_or_else(|| "🔒 Locked note".to_owned());
                    }
                    this.workspace.update(cx, |ws, cx| {
                        ws.open_loaded(loaded, cx);
                    });
                    this.sync_editor_to_active_tab(window, cx);
                }
                Err(err) => {
                    this.toast_message = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn apply_sync_report(&mut self, report: SyncCycleReport, cx: &mut Context<Self>) {
        self.sync_status = report.status;
        let reconcile = self
            .workspace
            .update(cx, |ws, cx| apply_pull_to_workspace(&report.pull, ws, cx));
        if let Ok(rec) = reconcile {
            if !rec.conflict_copies.is_empty() {
                self.toast_message = Some(format!(
                    "Sync conflict: saved {} conflict copy file(s) in SyncFolder",
                    rec.conflict_copies.len()
                ));
            } else if !rec.skipped_dirty_paths.is_empty() {
                self.toast_message = Some(
                    "Remote update pulled; unsaved open tab(s) kept intact.".to_owned(),
                );
            }
        }
        if let Some(j_entity) = self.journal_note.clone() {
            let (is_dirty, path_opt) = {
                let note = j_entity.read(cx);
                (note.is_dirty(), note.path.clone())
            };
            if let Some(path) = path_opt
                && report
                    .pull
                    .updated_paths
                    .iter()
                    .any(|p| canonical_path_key(p) == canonical_path_key(&path))
                && !is_dirty
                && let Ok(loaded) = read_note(&path)
            {
                let (mood, clean_body) = split_journal_content(&loaded.raw_text);
                self.journal_mood = mood;
                j_entity.update(cx, |note, _| {
                    note.reload_from_disk(&clean_body, default_line_ending(), loaded.mtime);
                });
                cx.notify();
            }
        }
        self.refresh_sidebar_entries(cx);
        if self.memory_gallery_modal.is_some() {
            let base = journal_base_folder(&cx.global::<Config>().sync);
            let refreshed = scan_memory_gallery(&base, &self.workspace_index);
            if let Some(mem) = &mut self.memory_gallery_modal {
                mem.items = refreshed;
            }
        }
        cx.notify();
    }

    fn mark_synced_save_if_needed(&mut self, saved_path: &Path, cx: &mut Context<Self>) {
        if matches!(self.sync_status, SyncStatus::NotConnected) {
            return;
        }
        let sync_cfg = cx.global::<Config>().sync.clone();
        let Some(sync_folder) = sync_cfg.sync_folder.as_ref() else {
            return;
        };
        if !is_path_in_sync_folder(sync_folder, saved_path) {
            return;
        }
        self.refresh_sidebar_entries(cx);
        if !is_syncable_disk_path_in_sync_folder(sync_folder, saved_path) {
            self.toast_message = Some(
                "Saved locally; only .md / .markdown notes and assets/ images sync to GitHub."
                    .to_owned(),
            );
            cx.notify();
            return;
        }

        self.sync_status = SyncStatus::PendingLocal;
        self.debounce_generation += 1;
        let expected_gen = self.debounce_generation;
        let delay = Duration::from_secs(sync_cfg.debounce_seconds.max(5));
        let coord = self.sync_coordinator.clone();

        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let should_run = this
                .update(cx, |this, cx| {
                    if this.debounce_generation != expected_gen
                        || this.sync_in_flight
                        || matches!(this.sync_status, SyncStatus::NotConnected)
                    {
                        return false;
                    }
                    this.sync_in_flight = true;
                    this.sync_status = SyncStatus::Syncing;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !should_run {
                return;
            }

            let cfg_now = this
                .update(cx, |_, cx| cx.global::<Config>().sync.clone())
                .unwrap_or(sync_cfg);
            let result = cx
                .background_executor()
                .spawn(async move { coord.sync_debounced_if_dirty(&cfg_now, true) })
                .await;

            let _ = this.update(cx, |this, cx| {
                this.sync_in_flight = false;
                match result {
                    Ok(Some(report)) => this.apply_sync_report(report, cx),
                    Ok(None) => {
                        this.sync_status = SyncStatus::Synced;
                        cx.notify();
                    }
                    Err(err) => {
                        this.sync_status = SyncStatus::Error(err.to_string());
                        this.toast_message = Some(format!("Auto-sync failed: {err}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn open_settings_modal(
        &mut self,
        category: SettingsCategory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cfg = cx.global::<Config>().0.clone();
        let state = SettingsModalState::new(category, &cfg, cx);
        let handle = state.focus.clone();
        self.settings_modal = Some(state);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn close_settings_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_modal = None;
        self.focus_active_content(window, cx);
        cx.notify();
    }

    fn on_sync_now(&mut self, _: &SyncNow, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.sync_status, SyncStatus::NotConnected) {
            self.open_settings_modal(SettingsCategory::SyncBackup, window, cx);
            return;
        }
        self.trigger_manual_sync(window, cx);
    }

    fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = CommandPaletteState::new(cx);
        let focus = state.focus.clone();
        self.command_palette = Some(state);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn toggle_zen_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.zen_mode = !self.zen_mode;
        self.toast_message = None;
        self.focus_active_content(window, cx);
        cx.notify();
    }

    fn palette_entries_for_workspace(&self) -> Vec<CommandEntry> {
        let mut notes = Vec::new();
        for card in self.workspace_index.query(&NoteListFilter::default()) {
            let title = if card.title.is_empty() {
                card.relative_path.clone()
            } else {
                card.title
            };
            notes.push((card.path, title));
        }
        let tags: Vec<String> = self
            .workspace_index
            .all_tags()
            .into_iter()
            .map(|(tag, _)| tag)
            .collect();
        build_palette_entries(&notes, &tags)
    }

    fn execute_palette_entry(
        &mut self,
        entry: &CommandEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.command_palette = None;
        if entry.kind == CommandKind::Journal {
            let today = Local::now().date_naive();
            let target = if entry.id.contains(&today.format("%Y-%m-%d").to_string()) {
                today
            } else {
                today - chrono::Duration::days(1)
            };
            self.journals_active = true;
            self.request_journal_date(target, target, window, cx);
            return;
        }
        if let Some(tag) = &entry.tag {
            self.journals_active = false;
            self.note_list.trash_mode = false;
            self.note_list.filter.scope = NoteListScope::Tag(tag.clone());
            self.note_list.is_open = true;
            self.refresh_sidebar_entries(cx);
            cx.notify();
            return;
        }
        if let Some(path) = &entry.path {
            self.open_card_path(path.clone(), window, cx);
            return;
        }
        if let Some(action) = entry.action {
            match action {
                PaletteAction::NewNote => self.on_new_note(&NewNote, window, cx),
                PaletteAction::OpenNote => self.on_open_note(&OpenNote, window, cx),
                PaletteAction::SaveNote => self.on_save_note(&SaveNote, window, cx),
                PaletteAction::ToggleZenMode => self.toggle_zen_mode(window, cx),
                PaletteAction::ToggleTheme => self.on_toggle_theme(&ToggleTheme, window, cx),
                PaletteAction::ToggleSidebar => self.toggle_sidebar(window, cx),
                PaletteAction::ToggleNoteList => {
                    self.note_list.is_open = !self.note_list.is_open;
                    cx.notify();
                }
                PaletteAction::ToggleProperties => {
                    window.dispatch_action(Box::new(ToggleProperties), cx);
                }
                PaletteAction::SyncNow => self.on_sync_now(&SyncNow, window, cx),
                PaletteAction::OpenSettings => {
                    self.open_settings_modal(SettingsCategory::Appearance, window, cx);
                }
                PaletteAction::OpenJournals => self.open_journals_view(window, cx),
                PaletteAction::OpenInsights => {
                    self.open_mood_insights_modal(Some(30), window, cx);
                }
                PaletteAction::OpenMemories => self.open_memory_gallery_modal(window, cx),
            }
        }
    }

    fn trigger_manual_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sync_in_flight {
            return;
        }
        let sync_cfg = cx.global::<Config>().sync.clone();
        self.sync_in_flight = true;
        self.sync_status = SyncStatus::Syncing;
        if let Some(settings) = &mut self.settings_modal {
            settings.sync.busy = true;
            settings.sync.error_message = None;
        }
        cx.notify();

        let coord = self.sync_coordinator.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { coord.sync_now(&sync_cfg) })
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                this.sync_in_flight = false;
                if let Some(settings) = &mut this.settings_modal {
                    settings.sync.busy = false;
                }
                match result {
                    Ok(report) => this.apply_sync_report(report, cx),
                    Err(err) => {
                        this.sync_status = SyncStatus::Error(err.to_string());
                        if let Some(settings) = &mut this.settings_modal {
                            settings.sync.error_message = Some(err.to_string());
                        } else {
                            this.toast_message = Some(format!("Sync failed: {err}"));
                        }
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn finish_modal_connection(
        &mut self,
        account: crate::app::sync::ConnectedAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.update_global::<Config, _>(|cfg, _| {
            cfg.sync.sync_folder = Some(account.sync_folder.clone());
            cfg.sync.repo_name = account.repo_name.clone();
            cfg.sync.github_username = Some(account.username.clone());
            cfg.sync.auth_mode = Some(account.auth_mode);
            cfg.persist();
        });
        let report = SyncCycleReport {
            status: if account.pull_outcome.conflict_copies.is_empty() {
                SyncStatus::Synced
            } else {
                SyncStatus::Conflict {
                    count: account.pull_outcome.conflict_copies.len(),
                }
            },
            pull: account.pull_outcome,
            push: crate::storage::git_sync::PushOutcome::NothingToPush,
        };
        self.apply_sync_report(report, cx);
        self.close_settings_modal(window, cx);
        self.toast_message = Some(format!("Connected GitHub sync as @{}", account.username));
        cx.notify();
    }

    fn find_repos_from_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(settings) = &mut self.settings_modal else {
            return;
        };
        let pat = settings.sync.pat_input.trim().to_owned();
        if pat.is_empty() {
            settings.sync.error_message =
                Some("Enter or paste your Personal Access Token first.".to_owned());
            cx.notify();
            return;
        }
        settings.sync.busy = true;
        settings.sync.error_message = None;
        cx.notify();

        let coord = self.sync_coordinator.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { coord.list_private_repos(&pat) })
                .await;

            let _ = this.update_in(cx, |this, _window, cx| match result {
                Ok((owner, repos)) => {
                    let names: Vec<String> = repos.into_iter().map(|r| r.name).collect();
                    let found_count = names.len();
                    if let Some(settings) = &mut this.settings_modal {
                        settings.sync.busy = false;
                        settings.sync.discovered_owner = Some(owner.clone());
                        settings.sync.accessible_repos = names.clone();
                        if !names.is_empty()
                            && !names
                                .iter()
                                .any(|r| r.eq_ignore_ascii_case(settings.sync.repo_name.trim()))
                        {
                            settings.sync.repo_name = names[0].clone();
                        }
                    }
                    this.toast_message = Some(if found_count == 0 {
                        format!("No existing private repos found for @{owner}; connecting will create one.")
                    } else {
                        format!("Found {found_count} private repo(s) for @{owner}.")
                    });
                    cx.notify();
                }
                Err(err) => {
                    if let Some(settings) = &mut this.settings_modal {
                        settings.sync.busy = false;
                        settings.sync.error_message = Some(err.to_string());
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn connect_pat_from_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(settings) = &mut self.settings_modal else {
            return;
        };
        let pat = settings.sync.pat_input.trim().to_owned();
        if pat.is_empty() {
            settings.sync.error_message =
                Some("Please enter or paste a Personal Access Token.".to_owned());
            cx.notify();
            return;
        }
        let sync_folder = settings.sync.sync_folder.clone();
        let repo_name = if settings.sync.repo_name.trim().is_empty() {
            DEFAULT_SYNC_REPO_NAME.to_owned()
        } else {
            settings.sync.repo_name.trim().to_owned()
        };
        settings.sync.busy = true;
        settings.sync.error_message = None;
        cx.notify();

        let coord = self.sync_coordinator.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { coord.connect_with_pat(&pat, &sync_folder, &repo_name) })
                .await;

            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(account) => this.finish_modal_connection(account, window, cx),
                Err(err) => {
                    if let Some(settings) = &mut this.settings_modal {
                        settings.sync.busy = false;
                        settings.sync.error_message = Some(err.to_string());
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn disconnect_from_modal(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let mut sync_cfg = cx.global::<Config>().sync.clone();
        match self.sync_coordinator.disconnect(&mut sync_cfg) {
            Ok(()) => {
                cx.update_global::<Config, _>(|cfg, _| {
                    cfg.sync = SyncConfig {
                        github_username: None,
                        auth_mode: None,
                        ..sync_cfg
                    };
                    cfg.persist();
                });
                self.sync_status = SyncStatus::NotConnected;
                self.toast_message =
                    Some("Disconnected GitHub sync (local SyncFolder files kept).".to_owned());
                cx.notify();
            }
            Err(err) => {
                if let Some(settings) = &mut self.settings_modal {
                    settings.sync.error_message = Some(err.to_string());
                }
                cx.notify();
            }
        }
    }
}

impl Render for NotepadWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let viewport_w = f32::from(window.viewport_size().width);
        let pane_layout = compute_pane_layout(
            viewport_w,
            self.zen_mode,
            self.sidebar.is_open,
            self.note_list.is_open,
            self.properties.is_open,
        );
        let ws = self.workspace.read(cx);
        let active_note = if self.journals_active {
            self.journal_note.as_ref().map(|n| n.read(cx))
        } else {
            ws.active_note().map(|n| n.read(cx))
        };
        let view_handle = cx.entity();
        let vas_yes = view_handle.clone();
        let vas_no = view_handle.clone();

        let tab_bar = render_tab_bar(
            ws,
            self.journals_active,
            pane_layout.show_properties,
            &self.sync_status,
            &theme,
            cx,
            {
                let view = view_handle.clone();
                move |window, cx| {
                    view.update(cx, |this, cx| this.toggle_sidebar(window, cx));
                }
            },
            {
                let view = view_handle.clone();
                move |window, cx| {
                    view.update(cx, |this, cx| this.on_new_note(&NewNote, window, cx));
                }
            },
            {
                let view = view_handle.clone();
                move |tab_id, window, cx| {
                    view.update(cx, |this, cx| this.select_tab(tab_id, window, cx));
                }
            },
            {
                let view = view_handle.clone();
                move |tab_id, window, cx| {
                    view.update(cx, |this, cx| this.request_close_tab(tab_id, window, cx));
                }
            },
            {
                let view = view_handle.clone();
                move |window, cx| {
                    view.update(cx, |this, cx| this.request_window_close(window, cx));
                }
            },
        );

        let status_bar = render_status_bar(active_note, &self.sync_status, &theme, {
            let view = view_handle.clone();
            move |window, cx| {
                view.update(cx, |this, cx| {
                    this.open_settings_modal(SettingsCategory::SyncBackup, window, cx);
                });
            }
        });

        let mut root = div()
            .relative()
            .track_focus(&self.root_focus)
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.bg_canvas)
            .text_color(theme.text_primary)
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.last_activity = Instant::now();
                if this.format_toolbar.active_menu.is_some() {
                    this.format_toolbar.close_menu();
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _, cx| {
                if this.format_toolbar.update_color_drag(ev.position, cx) {
                    cx.notify();
                }
            }))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(|this, _, window, cx| {
                if let Some((is_hl, hex)) = this.format_toolbar.finish_color_drag() {
                    let patch = crate::core::markdown::InlineStylePatch {
                        color: (!is_hl).then_some(Some(hex.clone())),
                        background_color: is_hl.then_some(Some(hex)),
                        ..Default::default()
                    };
                    if let Some(ed) = this.active_editor_entity() {
                        ed.update(cx, |e, cx| {
                            e.apply_style_patch(&patch, window, cx);
                        });
                    }
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(|this, _, _, _| {
                this.last_activity = Instant::now();
            }))
            .on_action(cx.listener(Self::on_new_note))
            .on_action(cx.listener(Self::on_open_note))
            .on_action(cx.listener(Self::on_save_note))
            .on_action(cx.listener(Self::on_save_note_as))
            .on_action(cx.listener(Self::on_sync_now))
            .on_action(cx.listener(|this, _: &OpenSyncSettings, window, cx| {
                this.open_settings_modal(SettingsCategory::SyncBackup, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenJournals, window, cx| {
                this.open_journals_view(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| {
                this.toggle_sidebar(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleNoteList, _window, cx| {
                this.note_list.is_open = !this.note_list.is_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleProperties, _window, cx| {
                this.properties.is_open = !this.properties.is_open;
                if this.properties.is_open {
                    let meta = this.active_note_metadata(cx);
                    this.properties.weather_input = meta.weather.unwrap_or_default();
                    this.properties.location_input = meta.location.unwrap_or_default();
                    this.properties.reminder_input = meta.reminder.unwrap_or_default();
                    this.refresh_active_properties_context(cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &NavigateBack, window, cx| {
                if this.workspace.update(cx, |ws, _| ws.go_back()).is_some() {
                    this.sync_editor_to_active_tab(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NavigateForward, window, cx| {
                if this.workspace.update(cx, |ws, _| ws.go_forward()).is_some() {
                    this.sync_editor_to_active_tab(window, cx);
                }
            }))
            .on_action(cx.listener(Self::on_toggle_theme))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(tab_id) = this.workspace.read(cx).active_tab_id() {
                    this.request_close_tab(tab_id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| {
                this.workspace.update(cx, |ws, _| ws.cycle_tab(1));
                this.sync_editor_to_active_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &PrevTab, window, cx| {
                this.workspace.update(cx, |ws, _| ws.cycle_tab(-1));
                this.sync_editor_to_active_tab(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenCommandPalette, window, cx| {
                this.open_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.open_settings_modal(SettingsCategory::Appearance, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleZenMode, window, cx| {
                this.toggle_zen_mode(window, cx);
            }))
            .on_action(cx.listener(|this, _: &DismissToast, window, cx| {
                if this.command_palette.is_some() {
                    this.command_palette = None;
                    this.focus_active_content(window, cx);
                } else if this.zen_mode {
                    this.zen_mode = false;
                }
                this.toast_message = None;
                this.format_toolbar.close_menu();
                cx.notify();
            }))
            .when(pane_layout.show_chrome, |el| el.child(tab_bar));

        if let Some(msg) = self.toast_message.clone() {
            let view = view_handle.clone();
            root = root.child(toast_banner(msg, &theme, move |_, cx| {
                view.update(cx, |this, cx| {
                    this.toast_message = None;
                    cx.notify();
                });
            }));
        }

        let sidebar_el = {
            let ws_ref = self.workspace.read(cx);
            let open_notes: Vec<(PathBuf, String, String)> = ws_ref
                .tabs()
                .iter()
                .filter_map(|t| {
                    let note = t.note.read(cx);
                    note.path
                        .as_ref()
                        .map(|p| (p.clone(), note.title.clone(), note.buffer().text()))
                })
                .collect();
            let active_path = ws_ref
                .active_note()
                .and_then(|n| n.read(cx).path.clone());
            let can_back = ws_ref.can_go_back();
            let can_fwd = ws_ref.can_go_forward();
            let cfg = cx.global::<Config>().clone();

            let v_back = view_handle.clone();
            let v_fwd = view_handle.clone();
            let v_fav_sec = view_handle.clone();
            let v_fld_sec = view_handle.clone();
            let v_open = view_handle.clone();
            let v_fav_def = view_handle.clone();
            let v_fav_rm = view_handle.clone();
            let v_new_cat = view_handle.clone();
            let v_new_fld = view_handle.clone();
            let v_new_note = view_handle.clone();
            let v_commit = view_handle.clone();
            let v_cancel = view_handle.clone();
            let v_key = view_handle.clone();
            let v_sb_scope = view_handle.clone();
            let v_sb_trash = view_handle.clone();
            let v_sb_insights = view_handle.clone();
            let v_sb_memories = view_handle.clone();
            let sb_tags = self.workspace_index.all_tags();
            let sb_colors = self.workspace_index.all_colors();

            let mut sidebar_render = self.sidebar.clone();
            sidebar_render.is_open = pane_layout.show_sidebar;
            render_sidebar(
                &sidebar_render,
                &self.sidebar_scan,
                &open_notes,
                active_path.as_deref(),
                self.journals_active,
                &cfg.favorite_categories,
                &sb_tags,
                &sb_colors,
                &self.note_list.filter.scope,
                self.note_list.trash_mode,
                self.trash_items.len(),
                cfg.app_lock.enabled,
                &cfg.sync,
                &self.sync_status,
                can_back,
                can_fwd,
                &theme,
                SidebarActions {
                    on_back: Box::new(move |window, cx| {
                        v_back.update(cx, |this, cx| {
                            if this.workspace.update(cx, |ws, _| ws.go_back()).is_some() {
                                this.sync_editor_to_active_tab(window, cx);
                            }
                        });
                    }),
                    on_forward: Box::new(move |window, cx| {
                        v_fwd.update(cx, |this, cx| {
                            if this.workspace.update(cx, |ws, _| ws.go_forward()).is_some() {
                                this.sync_editor_to_active_tab(window, cx);
                            }
                        });
                    }),
                    on_toggle_favorites_section: Box::new(move |_, cx| {
                        v_fav_sec.update(cx, |this, cx| {
                            this.sidebar.favorites_expanded = !this.sidebar.favorites_expanded;
                            cx.notify();
                        });
                    }),
                    on_toggle_folders_section: Box::new(move |_, cx| {
                        v_fld_sec.update(cx, |this, cx| {
                            this.sidebar.folders_expanded = !this.sidebar.folders_expanded;
                            cx.notify();
                        });
                    }),
                    on_open_note_path: Rc::new(move |path, window, cx| {
                        v_open.update(cx, |this, cx| {
                            this.open_note_from_path(path, window, cx);
                        });
                    }),
                    on_toggle_favorite_default: Rc::new(move |path, _, cx| {
                        v_fav_def.update(cx, |_this, cx| {
                            cx.update_global::<Config, _>(|cfg, _| {
                                toggle_favorite_in_category(&mut cfg.favorite_categories, None, &path);
                                cfg.persist();
                            });
                            cx.notify();
                        });
                    }),
                    on_remove_favorite_from_category: Rc::new(move |category, path, _, cx| {
                        v_fav_rm.update(cx, |_this, cx| {
                            cx.update_global::<Config, _>(|cfg, _| {
                                toggle_favorite_in_category(
                                    &mut cfg.favorite_categories,
                                    Some(&category),
                                    &path,
                                );
                                cfg.persist();
                            });
                            cx.notify();
                        });
                    }),
                    on_start_new_category: Box::new(move |window, cx| {
                        v_new_cat.update(cx, |this, cx| {
                            this.sidebar.favorites_expanded = true;
                            this.sidebar.search_active = false;
                            this.sidebar.inline_input_mode = Some(SidebarInlineInput::NewCategory);
                            this.sidebar.inline_input_text.clear();
                            window.focus(&this.sidebar.search_focus, cx);
                            cx.notify();
                        });
                    }),
                    on_start_new_folder: Box::new(move |window, cx| {
                        v_new_fld.update(cx, |this, cx| {
                            this.sidebar.folders_expanded = true;
                            this.sidebar.search_active = false;
                            this.sidebar.inline_input_mode = Some(SidebarInlineInput::NewFolder);
                            this.sidebar.inline_input_text.clear();
                            window.focus(&this.sidebar.search_focus, cx);
                            cx.notify();
                        });
                    }),
                    on_start_new_note_in_folder: Rc::new(move |folder_opt, window, cx| {
                        v_new_note.update(cx, |this, cx| {
                            this.sidebar.folders_expanded = true;
                            this.sidebar.search_active = false;
                            this.sidebar.inline_input_mode =
                                Some(SidebarInlineInput::NewNoteInFolder(folder_opt));
                            this.sidebar.inline_input_text.clear();
                            window.focus(&this.sidebar.search_focus, cx);
                            cx.notify();
                        });
                    }),
                    on_commit_inline_input: Rc::new(move |window, cx| {
                        v_commit.update(cx, |this, cx| {
                            this.commit_sidebar_inline_input(window, cx);
                        });
                    }),
                    on_cancel_inline_input: Rc::new(move |window, cx| {
                        v_cancel.update(cx, |this, cx| {
                            this.sidebar.inline_input_mode = None;
                            this.sidebar.inline_input_text.clear();
                            this.focus_active_content(window, cx);
                            cx.notify();
                        });
                    }),
                    on_search_key_down: Box::new(move |event, window, cx| {
                        v_key.update(cx, |this, cx| {
                            if event.keystroke.key == "escape" {
                                this.sidebar.search_active = false;
                                this.sidebar.inline_input_mode = None;
                                this.sidebar.inline_input_text.clear();
                                this.focus_active_content(window, cx);
                                cx.notify();
                                return;
                            }
                            if event.keystroke.key == "enter"
                                && this.sidebar.inline_input_mode.is_some()
                            {
                                cx.stop_propagation();
                                this.commit_sidebar_inline_input(window, cx);
                                return;
                            }
                            if this.sidebar.handle_key_down(event) {
                                cx.stop_propagation();
                                cx.notify();
                            }
                        });
                    }),
                    on_select_scope: Rc::new(move |scope, _window, cx| {
                        v_sb_scope.update(cx, |this, cx| {
                            this.note_list.trash_mode = false;
                            this.note_list.filter.scope = scope;
                            this.note_list.is_open = true;
                            this.journals_active = false;
                            this.refresh_sidebar_entries(cx);
                            cx.notify();
                        });
                    }),
                    on_select_trash: Box::new(move |_, cx| {
                        v_sb_trash.update(cx, |this, cx| {
                            this.note_list.trash_mode = true;
                            this.note_list.is_open = true;
                            this.refresh_sidebar_entries(cx);
                            cx.notify();
                        });
                    }),
                    on_open_insights: Box::new(move |window, cx| {
                        v_sb_insights.update(cx, |this, cx| {
                            this.open_mood_insights_modal(Some(30), window, cx);
                        });
                    }),
                    on_open_memories: Box::new(move |window, cx| {
                        v_sb_memories.update(cx, |this, cx| {
                            this.open_memory_gallery_modal(window, cx);
                        });
                    }),
                },
            )
        };

        let locked_disk_info = self.active_locked_disk_note(cx);
        let is_temp_unlocked = locked_disk_info
            .as_ref()
            .is_some_and(|(canon, _, _)| self.temp_unlocked_notes.contains_key(canon));
        let show_locked_card = locked_disk_info.is_some() && !is_temp_unlocked;

        let main_pane: AnyElement = if let Some((_canon, lock_title, _raw)) =
            locked_disk_info.filter(|(canon, _, _)| !self.temp_unlocked_notes.contains_key(canon))
        {
            let vu_temp = view_handle.clone();
            let vu_perm = view_handle.clone();
            let vu_focus = view_handle.clone();
            let vu_key = view_handle.clone();
            render_locked_note_card(
                &lock_title,
                &self.locked_note_unlock,
                &theme,
                LockedNoteUnlockActions {
                    on_unlock_temp: Box::new(move |window, cx| {
                        vu_temp.update(cx, |this, cx| {
                            this.unlock_active_note_with_passphrase(false, window, cx);
                        });
                    }),
                    on_decrypt_perm: Box::new(move |window, cx| {
                        vu_perm.update(cx, |this, cx| {
                            this.unlock_active_note_with_passphrase(true, window, cx);
                        });
                    }),
                    on_focus_input: Box::new(move |window, cx| {
                        vu_focus.update(cx, |this, cx| {
                            window.focus(&this.locked_note_unlock.focus, cx);
                            cx.notify();
                        });
                    }),
                    on_key_down: Box::new(move |ev, window, cx| {
                        vu_key.update(cx, |this, cx| {
                            if ev.keystroke.key == "enter" {
                                cx.stop_propagation();
                                this.unlock_active_note_with_passphrase(false, window, cx);
                                return;
                            }
                            if this.locked_note_unlock.handle_key_down(ev) {
                                cx.stop_propagation();
                                cx.notify();
                            }
                        });
                    }),
                },
            )
        } else if self.journals_active {
            let base_folder = journal_base_folder(&cx.global::<Config>().sync);
            let current_journal_path = journal_file_path(&base_folder, self.journal.selected_date);
            let current_mood = self.journal_mood;
            let fav_categories = cx.global::<Config>().favorite_categories.clone();
            let v_prev = view_handle.clone();
            let v_next = view_handle.clone();
            let v_date = view_handle.clone();
            let v_today = view_handle.clone();
            let v_create = view_handle.clone();
            let v_mood = view_handle.clone();
            let v_fav_def = view_handle.clone();
            let v_fav_pick = view_handle.clone();
            let v_fav_cat = view_handle.clone();

            render_journal_view(
                &self.journal,
                &base_folder,
                &current_journal_path,
                current_mood,
                &fav_categories,
                self.journal_editor.clone(),
                &theme,
                JournalViewActions {
                    on_prev_week: Box::new(move |window, cx| {
                        v_prev.update(cx, |this, cx| {
                            let next_anchor = shift_week(this.journal.week_anchor, -1);
                            let next_sel = shift_week(this.journal.selected_date, -1);
                            this.request_journal_date(next_sel, next_anchor, window, cx);
                        });
                    }),
                    on_next_week: Box::new(move |window, cx| {
                        v_next.update(cx, |this, cx| {
                            let next_anchor = shift_week(this.journal.week_anchor, 1);
                            let next_sel = shift_week(this.journal.selected_date, 1);
                            this.request_journal_date(next_sel, next_anchor, window, cx);
                        });
                    }),
                    on_select_date: Arc::new(move |date, window, cx| {
                        v_date.update(cx, |this, cx| {
                            let anchor = this.journal.week_anchor;
                            this.request_journal_date(date, anchor, window, cx);
                        });
                    }),
                    on_jump_today: Box::new(move |window, cx| {
                        v_today.update(cx, |this, cx| {
                            let today = Local::now().date_naive();
                            this.request_journal_date(today, today, window, cx);
                        });
                    }),
                    on_create_journal: Box::new(move |window, cx| {
                        v_create.update(cx, |this, cx| {
                            this.create_active_journal(window, cx);
                        });
                    }),
                    on_select_mood: Arc::new(move |score, window, cx| {
                        v_mood.update(cx, |this, cx| {
                            this.set_journal_mood(score, window, cx);
                        });
                    }),
                    on_toggle_favorite_default: Box::new(move |window, cx| {
                        v_fav_def.update(cx, |this, cx| {
                            if this.journal_note.is_none() {
                                this.create_active_journal(window, cx);
                            }
                            let base = journal_base_folder(&cx.global::<Config>().sync);
                            let path = journal_file_path(&base, this.journal.selected_date);
                            cx.update_global::<Config, _>(|cfg, _| {
                                toggle_favorite_in_category(&mut cfg.favorite_categories, None, &path);
                                cfg.persist();
                            });
                            cx.notify();
                        });
                    }),
                    on_toggle_favorite_picker: Box::new(move |_, cx| {
                        v_fav_pick.update(cx, |this, cx| {
                            this.journal.fav_picker_open = !this.journal.fav_picker_open;
                            cx.notify();
                        });
                    }),
                    on_toggle_favorite_category: Arc::new(move |cat_name, window, cx| {
                        v_fav_cat.update(cx, |this, cx| {
                            if this.journal_note.is_none() {
                                this.create_active_journal(window, cx);
                            }
                            let base = journal_base_folder(&cx.global::<Config>().sync);
                            let path = journal_file_path(&base, this.journal.selected_date);
                            cx.update_global::<Config, _>(|cfg, _| {
                                toggle_favorite_in_category(
                                    &mut cfg.favorite_categories,
                                    Some(&cat_name),
                                    &path,
                                );
                                cfg.persist();
                            });
                            cx.notify();
                        });
                    }),
                },
            )
        } else {
            self.editor.clone().into_any_element()
        };

        let raw_mode = self
            .active_editor_entity()
            .is_some_and(|ed| ed.read(cx).raw_mode);
        let active_style = self
            .active_editor_entity()
            .map(|ed| ed.read(cx).active_style(cx))
            .unwrap_or_default();
        let config_snap = cx.global::<Config>().clone();

        let vt_menu = view_handle.clone();
        let vt_apply = view_handle.clone();
        let vt_wheel = view_handle.clone();
        let vt_slider = view_handle.clone();
        let vt_clear = view_handle.clone();
        let vt_img = view_handle.clone();
        let vt_raw = view_handle.clone();

        let format_toolbar_visible =
            !show_locked_card && (!self.journals_active || self.journal_editor.is_some());
        let active_style_for_toggle = active_style.clone();
        let format_toolbar_el = format_toolbar_visible.then(|| {
            render_format_toolbar(
                &mut self.format_toolbar,
                FormatToolbarProps {
                    raw_mode,
                    active_style: &active_style,
                    config: &config_snap,
                    theme: &theme,
                },
                window,
                cx,
                FormatToolbarActions {
                    on_toggle_menu: Arc::new(move |menu, _w, cx| {
                        let style_snap = active_style_for_toggle.clone();
                        vt_menu.update(cx, |this, cx| {
                            if this.format_toolbar.active_menu == Some(menu) {
                                this.format_toolbar.close_menu();
                            } else {
                                this.format_toolbar.active_menu = Some(menu);
                                this.format_toolbar.color_picker.synced_for_menu = None;
                                this.format_toolbar
                                    .sync_picker_for_menu(menu, &style_snap, cx);
                            }
                            cx.notify();
                        });
                    }),
                    on_apply_style: Arc::new(move |patch, close_menu, window, cx| {
                        vt_apply.update(cx, |this, cx| {
                            if close_menu {
                                this.format_toolbar.close_menu();
                            }
                            if let Some(ed) = this.active_editor_entity() {
                                ed.update(cx, |e, cx| {
                                    e.apply_style_patch(&patch, window, cx);
                                    window.focus(&e.focus_handle(cx), cx);
                                });
                            }
                            cx.notify();
                        });
                    }),
                    on_wheel_mouse_down: Arc::new(move |pos, is_hl, _w, cx| {
                        vt_wheel.update(cx, |this, cx| {
                            this.format_toolbar.begin_wheel_drag(pos, is_hl, cx);
                            cx.notify();
                        });
                    }),
                    on_slider_mouse_down: Arc::new(move |pos, is_hl, _w, cx| {
                        vt_slider.update(cx, |this, cx| {
                            this.format_toolbar.begin_value_drag(pos, is_hl, cx);
                            cx.notify();
                        });
                    }),
                    on_clear_style: Box::new(move |window, cx| {
                        vt_clear.update(cx, |this, cx| {
                            this.format_toolbar.close_menu();
                            if let Some(ed) = this.active_editor_entity() {
                                ed.update(cx, |e, cx| {
                                    e.clear_selection_style(window, cx);
                                    window.focus(&e.focus_handle(cx), cx);
                                });
                            }
                            cx.notify();
                        });
                    }),
                    on_insert_image: Box::new(move |window, cx| {
                        vt_img.update(cx, |this, cx| {
                            this.format_toolbar.close_menu();
                            this.insert_image_via_picker(window, cx);
                        });
                    }),
                    on_toggle_raw_mode: Box::new(move |window, cx| {
                        vt_raw.update(cx, |this, cx| {
                            this.format_toolbar.close_menu();
                            if let Some(ed) = this.active_editor_entity() {
                                ed.update(cx, |e, cx| e.toggle_raw_mode(window, cx));
                            }
                            cx.notify();
                        });
                    }),
                },
            )
        });

        let active_card_path: Option<PathBuf> = if self.journals_active {
            Some(journal_file_path(
                &journal_base_folder(&cx.global::<Config>().sync),
                self.journal.selected_date,
            ))
        } else {
            self.workspace
                .read(cx)
                .active_note()
                .and_then(|n| n.read(cx).path.clone())
        };
        let selected_journal_iso = self.journal.selected_date.format("%Y-%m-%d").to_string();
        let nl_close = view_handle.clone();
        let nl_new = view_handle.clone();
        let nl_scope = view_handle.clone();
        let nl_sort = view_handle.clone();
        let nl_focus = view_handle.clone();
        let nl_clear = view_handle.clone();
        let nl_prev_m = view_handle.clone();
        let nl_next_m = view_handle.clone();
        let nl_hm_date = view_handle.clone();
        let nl_open = view_handle.clone();
        let nl_restore = view_handle.clone();
        let nl_del_trash = view_handle.clone();
        let nl_empty_trash = view_handle.clone();
        let nl_key = view_handle.clone();
        let mut note_list_render = self.note_list.clone();
        note_list_render.is_open = pane_layout.show_note_list;
        let note_list_el = render_note_list_pane(
            &note_list_render,
            &self.workspace_index,
            &self.trash_items,
            active_card_path.as_ref(),
            &selected_journal_iso,
            &theme,
            NoteListActions {
                on_close: Box::new(move |_, cx| {
                    nl_close.update(cx, |this, cx| {
                        this.note_list.is_open = false;
                        cx.notify();
                    });
                }),
                on_new_note: Box::new(move |window, cx| {
                    nl_new.update(cx, |this, cx| {
                        if this.note_list.filter.scope == NoteListScope::Journals {
                            this.create_active_journal(window, cx);
                        } else {
                            this.on_new_note(&NewNote, window, cx);
                        }
                    });
                }),
                on_set_scope: Rc::new(move |scope, _, cx| {
                    nl_scope.update(cx, |this, cx| {
                        this.note_list.trash_mode = false;
                        this.note_list.filter.scope = scope;
                        this.refresh_sidebar_entries(cx);
                        cx.notify();
                    });
                }),
                on_cycle_sort: Box::new(move |_, cx| {
                    nl_sort.update(cx, |this, cx| {
                        this.note_list.filter.sort = match this.note_list.filter.sort {
                            NoteSortOrder::UpdatedDesc => NoteSortOrder::CreatedDesc,
                            NoteSortOrder::CreatedDesc => NoteSortOrder::TitleAsc,
                            NoteSortOrder::TitleAsc => NoteSortOrder::UpdatedDesc,
                        };
                        cx.notify();
                    });
                }),
                on_focus_search: Box::new(move |_, cx| {
                    nl_focus.update(cx, |this, cx| {
                        this.note_list.search_active = true;
                        cx.notify();
                    });
                }),
                on_clear_search: Box::new(move |_, cx| {
                    nl_clear.update(cx, |this, cx| {
                        this.note_list.filter.search_query.clear();
                        cx.notify();
                    });
                }),
                on_prev_month: Box::new(move |_, cx| {
                    nl_prev_m.update(cx, |this, cx| {
                        if this.note_list.heatmap_month == 1 {
                            this.note_list.heatmap_month = 12;
                            this.note_list.heatmap_year -= 1;
                        } else {
                            this.note_list.heatmap_month -= 1;
                        }
                        cx.notify();
                    });
                }),
                on_next_month: Box::new(move |_, cx| {
                    nl_next_m.update(cx, |this, cx| {
                        if this.note_list.heatmap_month == 12 {
                            this.note_list.heatmap_month = 1;
                            this.note_list.heatmap_year += 1;
                        } else {
                            this.note_list.heatmap_month += 1;
                        }
                        cx.notify();
                    });
                }),
                on_select_heatmap_date: Rc::new(move |date, window, cx| {
                    nl_hm_date.update(cx, |this, cx| {
                        this.journals_active = true;
                        this.request_journal_date(date, date, window, cx);
                    });
                }),
                on_open_card: Rc::new(move |path, window, cx| {
                    nl_open.update(cx, |this, cx| {
                        this.open_card_path(path, window, cx);
                    });
                }),
                on_restore_trash: Rc::new(move |trash_id, window, cx| {
                    nl_restore.update(cx, |this, cx| {
                        let base = journal_base_folder(&cx.global::<Config>().sync);
                        match restore_from_trash(&base, &trash_id) {
                            Ok(restored_path) => {
                                this.refresh_sidebar_entries(cx);
                                if restored_path.is_file() {
                                    this.open_card_path(restored_path, window, cx);
                                } else {
                                    cx.notify();
                                }
                            }
                            Err(err) => {
                                this.toast_message = Some(err.to_string());
                                cx.notify();
                            }
                        }
                    });
                }),
                on_delete_trash_forever: Rc::new(move |trash_id, _, cx| {
                    nl_del_trash.update(cx, |this, cx| {
                        let base = journal_base_folder(&cx.global::<Config>().sync);
                        match delete_forever(&base, &trash_id) {
                            Ok(()) => {
                                this.refresh_sidebar_entries(cx);
                                cx.notify();
                            }
                            Err(err) => {
                                this.toast_message = Some(err.to_string());
                                cx.notify();
                            }
                        }
                    });
                }),
                on_empty_trash: Box::new(move |_, cx| {
                    nl_empty_trash.update(cx, |this, cx| {
                        let base = journal_base_folder(&cx.global::<Config>().sync);
                        match empty_trash(&base) {
                            Ok(n) => {
                                this.refresh_sidebar_entries(cx);
                                this.toast_message = Some(format!("Deleted {n} trashed item(s) forever."));
                                cx.notify();
                            }
                            Err(err) => {
                                this.toast_message = Some(err.to_string());
                                cx.notify();
                            }
                        }
                    });
                }),
                on_key_down: Box::new(move |ev, _, cx| {
                    nl_key.update(cx, |this, cx| {
                        if !this.note_list.search_active {
                            return;
                        }
                        if ev.keystroke.key == "escape" {
                            this.note_list.search_active = false;
                            cx.notify();
                            return;
                        }
                        if ev.keystroke.key == "backspace" {
                            this.note_list.filter.search_query.pop();
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        if !ev.keystroke.modifiers.control
                            && !ev.keystroke.modifiers.platform
                            && !ev.keystroke.modifiers.alt
                            && let Some(ch) = ev.keystroke.key_char.as_deref()
                            && !ch.chars().any(char::is_control)
                        {
                            this.note_list.filter.search_query.push_str(ch);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    });
                }),
            },
        );

        let prop_note_ref = if self.journals_active {
            self.journal_note.as_ref().map(|n| n.read(cx))
        } else {
            self.workspace.read(cx).active_note().map(|n| n.read(cx))
        };
        let prop_meta = self.active_note_metadata(cx);
        let prop_cats = cx.global::<Config>().favorite_categories.clone();
        let vp_close = view_handle.clone();
        let vp_fav = view_handle.clone();
        let vp_patch = view_handle.clone();
        let vp_focus = view_handle.clone();
        let vp_commit = view_handle.clone();
        let vp_trash = view_handle.clone();
        let vp_sel_rev = view_handle.clone();
        let vp_res_rev = view_handle.clone();
        let vp_open_rel = view_handle.clone();
        let vp_export = view_handle.clone();
        let vp_key = view_handle.clone();
        let mut properties_render = self.properties.clone();
        properties_render.is_open = pane_layout.show_properties;
        let properties_el = render_properties_drawer(
            &properties_render,
            prop_note_ref,
            &prop_meta,
            &prop_cats,
            &theme,
            PropertiesDrawerActions {
                on_close: Box::new(move |_, cx| {
                    vp_close.update(cx, |this, cx| {
                        this.properties.is_open = false;
                        this.properties.active_field = None;
                        this.properties.reminder_picker_open = false;
                        cx.notify();
                    });
                }),
                on_toggle_favorite_category: Arc::new(move |cat_name, _, cx| {
                    vp_fav.update(cx, |this, cx| {
                        let target_path = if this.journals_active {
                            Some(journal_file_path(
                                &journal_base_folder(&cx.global::<Config>().sync),
                                this.journal.selected_date,
                            ))
                        } else {
                            this.workspace
                                .read(cx)
                                .active_note()
                                .and_then(|n| n.read(cx).path.clone())
                        };
                        if let Some(p) = target_path {
                            cx.update_global::<Config, _>(|cfg, _| {
                                toggle_favorite_in_category(
                                    &mut cfg.favorite_categories,
                                    Some(&cat_name),
                                    &p,
                                );
                                cfg.persist();
                            });
                            this.refresh_sidebar_entries(cx);
                            cx.notify();
                        }
                    });
                }),
                on_patch_metadata: Arc::new(move |patch, window, cx| {
                    vp_patch.update(cx, |this, cx| {
                        this.patch_active_note_metadata(&patch, window, cx);
                    });
                }),
                on_focus_field: Arc::new(move |field, window, cx| {
                    vp_focus.update(cx, |this, cx| {
                        this.properties.active_field = Some(field);
                        let meta = this.active_note_metadata(cx);
                        if field == DrawerField::Weather && this.properties.weather_input.is_empty()
                        {
                            this.properties.weather_input = meta.weather.unwrap_or_default();
                        } else if field == DrawerField::Location
                            && this.properties.location_input.is_empty()
                        {
                            this.properties.location_input = meta.location.unwrap_or_default();
                        } else if field == DrawerField::Reminder
                            && this.properties.reminder_input.is_empty()
                        {
                            this.properties.reminder_input = meta.reminder.unwrap_or_default();
                        }
                        window.focus(&this.properties.focus, cx);
                        cx.notify();
                    });
                }),
                on_commit_field: Arc::new(move |field, window, cx| {
                    vp_commit.update(cx, |this, cx| {
                        this.commit_drawer_field(field, window, cx);
                    });
                }),
                on_reminder_picker: Arc::new({
                    let vp_rem_picker = view_handle.clone();
                    move |action, window, cx| {
                        vp_rem_picker.update(cx, |this, cx| {
                            let current = this.active_note_metadata(cx).reminder;
                            if let Some(ts) = this
                                .properties
                                .apply_reminder_picker_action(action, current.as_deref())
                            {
                                this.patch_active_note_metadata(
                                    &NoteMetadataPatch {
                                        reminder: Some(Some(ts)),
                                        ..Default::default()
                                    },
                                    window,
                                    cx,
                                );
                            }
                            cx.notify();
                        });
                    }
                }),
                on_move_to_trash: Box::new(move |window, cx| {
                    vp_trash.update(cx, |this, cx| {
                        this.move_active_note_to_trash(window, cx);
                    });
                }),
                on_select_revision: Arc::new(move |rev_id, _, cx| {
                    vp_sel_rev.update(cx, |this, cx| {
                        if this.properties.selected_revision_id.as_deref() == Some(rev_id.as_str()) {
                            this.properties.selected_revision_id = None;
                            this.properties.diff_hunks.clear();
                        } else {
                            this.properties.selected_revision_id = Some(rev_id);
                            this.refresh_active_properties_context(cx);
                        }
                        cx.notify();
                    });
                }),
                on_restore_revision: Arc::new(move |rev_id, window, cx| {
                    vp_res_rev.update(cx, |this, cx| {
                        let target_path = if this.journals_active {
                            this.journal_note.as_ref().and_then(|n| n.read(cx).path.clone())
                        } else {
                            this.workspace
                                .read(cx)
                                .active_note()
                                .and_then(|n| n.read(cx).path.clone())
                        };
                        let Some(path) = target_path else {
                            return;
                        };
                        let Some((base, rel)) = this.rel_path_in_base(&path, cx) else {
                            return;
                        };
                        match restore_revision(&base, &rel, &rev_id) {
                            Ok(restored_raw) => {
                                if this.journals_active {
                                    this.load_journal_for_date(this.journal.selected_date, window, cx);
                                } else if let Some(note_entity) =
                                    this.workspace.read(cx).active_note().cloned()
                                {
                                    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                                    note_entity.update(cx, |note, cx| {
                                        let len = note.buffer().text().len();
                                        note.mutate_buffer(|buf| {
                                            buf.replace_range(Some(0..len), &restored_raw);
                                        });
                                        note.mark_saved(path.clone(), mtime);
                                        cx.notify();
                                    });
                                }
                                this.mark_synced_save_if_needed(&path, cx);
                                this.refresh_active_properties_context(cx);
                                this.toast_message = Some("Restored snapshot.".to_owned());
                                cx.notify();
                            }
                            Err(err) => {
                                this.toast_message = Some(err.to_string());
                                cx.notify();
                            }
                        }
                    });
                }),
                on_open_linked_rel_path: Arc::new(move |rel, window, cx| {
                    vp_open_rel.update(cx, |this, cx| {
                        let base = journal_base_folder(&cx.global::<Config>().sync);
                        this.open_card_path(base.join(rel), window, cx);
                    });
                }),
                on_export_note: Arc::new(move |fmt, window, cx| {
                    vp_export.update(cx, |this, cx| {
                        this.export_active_note(fmt, window, cx);
                    });
                }),
                on_key_down: Box::new(move |ev, window, cx| {
                    vp_key.update(cx, |this, cx| {
                        if ev.keystroke.key == "escape" {
                            this.properties.active_field = None;
                            this.focus_active_content(window, cx);
                            cx.notify();
                            return;
                        }
                        if ev.keystroke.key == "enter"
                            && let Some(f) = this.properties.active_field
                        {
                            cx.stop_propagation();
                            this.commit_drawer_field(f, window, cx);
                            return;
                        }
                        if this.properties.handle_key_down(ev) {
                            cx.stop_propagation();
                            cx.notify();
                        }
                    });
                }),
            },
        );

        let due_reminder_el = self
            .reminders
            .iter()
            .find(|r| r.is_due && !self.dismissed_reminder_ids.contains(&r.id))
            .cloned()
            .map(|rem| {
                let v_open = view_handle.clone();
                let v_snooze = view_handle.clone();
                let v_dismiss = view_handle.clone();
                let id_snooze = rem.id.clone();
                let id_dismiss = rem.id.clone();
                let rem_rel = rem.target_rel_path.clone();
                let rem_jdate = rem.journal_date.clone();
                let is_once = rem.repeat == crate::app::reminders::ReminderRepeat::Once;

                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(6.0))
                    .bg(theme.bg_card_selected)
                    .border_b_1()
                    .border_color(theme.accent_primary)
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme.text_primary)
                            .truncate()
                            .child(format!("⏰ Reminder: {} ({})", rem.title, rem.due_at_iso)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("rem-banner-open")
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(theme.bg_canvas)
                                    .border_1()
                                    .border_color(theme.border_hairline)
                                    .text_size(px(11.0))
                                    .text_color(theme.accent_primary)
                                    .cursor_pointer()
                                    .on_click(move |_, w, cx| {
                                        v_open.update(cx, |this, cx| {
                                            if let Some(j_iso) = &rem_jdate
                                                && let Ok(d) = NaiveDate::parse_from_str(j_iso, "%Y-%m-%d")
                                            {
                                                this.journals_active = true;
                                                this.request_journal_date(d, d, w, cx);
                                            } else if let Some(rel) = &rem_rel {
                                                let base = journal_base_folder(&cx.global::<Config>().sync);
                                                this.open_card_path(base.join(rel), w, cx);
                                            }
                                        });
                                    })
                                    .child("Open"),
                            )
                            .when(is_once, |el| {
                                el.child(
                                    div()
                                        .id("rem-banner-snooze")
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(5.0))
                                        .bg(theme.bg_canvas)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(11.0))
                                        .text_color(theme.text_secondary)
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            v_snooze.update(cx, |this, cx| {
                                                if let Some(rel) = &rem.target_rel_path {
                                                    let base = journal_base_folder(&cx.global::<Config>().sync);
                                                    let p = base.join(rel);
                                                    if let Ok(raw) = std::fs::read_to_string(&p) {
                                                        let next = snooze_reminder_timestamp(Local::now().naive_local(), 15);
                                                        let updated = apply_note_metadata_patch(
                                                            &raw,
                                                            &NoteMetadataPatch {
                                                                reminder: Some(Some(next)),
                                                                ..Default::default()
                                                            },
                                                        );
                                                        let _ = write_note(&p, &updated, None, true);
                                                        this.mark_synced_save_if_needed(&p, cx);
                                                    }
                                                }
                                                this.dismissed_reminder_ids.insert(id_snooze.clone());
                                                this.refresh_sidebar_entries(cx);
                                                cx.notify();
                                            });
                                        })
                                        .child("Snooze 15m"),
                                )
                            })
                            .child(
                                div()
                                    .id("rem-banner-dismiss")
                                    .px(px(6.0))
                                    .py(px(3.0))
                                    .text_size(px(11.0))
                                    .text_color(rgb(0xef4444))
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        v_dismiss.update(cx, |this, cx| {
                                            this.dismissed_reminder_ids.insert(id_dismiss.clone());
                                            cx.notify();
                                        });
                                    })
                                    .child("×"),
                            ),
                    )
            });

        root = root
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .child(sidebar_el)
                    .child(note_list_el)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .children(due_reminder_el)
                            .when(pane_layout.show_chrome, |el| el.children(format_toolbar_el))
                            .child(main_pane),
                    )
                    .child(properties_el)
                    .when(self.zen_mode, |el| {
                        let vz = view_handle.clone();
                        el.child(
                            div()
                                .id("zen-exit-pill")
                                .absolute()
                                .top(px(14.0))
                                .right(px(18.0))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded_full()
                                .bg(theme.bg_elevated)
                                .border_1()
                                .border_color(theme.border_subtle)
                                .text_size(px(11.5))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(theme.bg_tab_hover))
                                .on_click(move |_, w, cx| {
                                    vz.update(cx, |this, cx| this.toggle_zen_mode(w, cx));
                                })
                                .child(lucide_icon(FolioIcon::Minimize2, 13.0, theme.text_secondary))
                                .child("Exit Zen · Esc"),
                        )
                    }),
            )
            .when(pane_layout.show_chrome, |el| el.child(status_bar));

        if let Some(ins_state) = &self.mood_insights_modal {
            let vi_close = view_handle.clone();
            let vi_win = view_handle.clone();
            let vi_open = view_handle.clone();
            let vi_key = view_handle.clone();
            root = root.child(render_mood_insights_modal(
                ins_state,
                &theme,
                MoodInsightsActions {
                    on_close: Rc::new(move |window, cx| {
                        vi_close.update(cx, |this, cx| {
                            this.mood_insights_modal = None;
                            this.focus_active_content(window, cx);
                            cx.notify();
                        });
                    }),
                    on_select_window: Rc::new(move |win, window, cx| {
                        vi_win.update(cx, |this, cx| {
                            this.open_mood_insights_modal(win, window, cx);
                        });
                    }),
                    on_open_note_rel: Rc::new(move |rel, window, cx| {
                        vi_open.update(cx, |this, cx| {
                            this.mood_insights_modal = None;
                            let base = journal_base_folder(&cx.global::<Config>().sync);
                            this.open_card_path(base.join(rel), window, cx);
                        });
                    }),
                    on_key_down: Box::new(move |ev, window, cx| {
                        if ev.keystroke.key == "escape" {
                            cx.stop_propagation();
                            vi_key.update(cx, |this, cx| {
                                this.mood_insights_modal = None;
                                this.focus_active_content(window, cx);
                                cx.notify();
                            });
                        }
                    }),
                },
            ));
        }

        if let Some(mem_state) = &self.memory_gallery_modal {
            let vm_close = view_handle.clone();
            let vm_open_lb = view_handle.clone();
            let vm_close_lb = view_handle.clone();
            let vm_step = view_handle.clone();
            let vm_open_parent = view_handle.clone();
            let vm_ctx = view_handle.clone();
            let vm_clear = view_handle.clone();
            let vm_key = view_handle.clone();
            root = root.child(render_memory_gallery_modal(
                mem_state,
                &theme,
                MemoryGalleryActions {
                    on_close: Box::new(move |window, cx| {
                        vm_close.update(cx, |this, cx| {
                            this.memory_gallery_modal = None;
                            this.focus_active_content(window, cx);
                            cx.notify();
                        });
                    }),
                    on_open_lightbox: Rc::new(move |idx, _, cx| {
                        vm_open_lb.update(cx, |this, cx| {
                            if let Some(m) = &mut this.memory_gallery_modal {
                                m.context_menu = None;
                                m.lightbox_index = Some(idx);
                            }
                            cx.notify();
                        });
                    }),
                    on_close_lightbox: Box::new(move |_, cx| {
                        vm_close_lb.update(cx, |this, cx| {
                            if let Some(m) = &mut this.memory_gallery_modal {
                                m.context_menu = None;
                                m.lightbox_index = None;
                            }
                            cx.notify();
                        });
                    }),
                    on_step_lightbox: Rc::new(move |delta, _, cx| {
                        vm_step.update(cx, |this, cx| {
                            if let Some(m) = &mut this.memory_gallery_modal {
                                m.context_menu = None;
                                let len = m.filtered_items().len();
                                if len > 0
                                    && let Some(cur) = m.lightbox_index
                                {
                                    let next = ((cur as isize + delta).rem_euclid(len as isize)) as usize;
                                    m.lightbox_index = Some(next);
                                }
                            }
                            cx.notify();
                        });
                    }),
                    on_open_parent: Rc::new(move |p, window, cx| {
                        vm_open_parent.update(cx, |this, cx| {
                            this.memory_gallery_modal = None;
                            this.open_card_path(p, window, cx);
                        });
                    }),
                    on_context_action: Rc::new(move |action, window, cx| {
                        vm_ctx.update(cx, |this, cx| match action {
                            GalleryContextAction::OpenMenu(item, pos) => {
                                if let Some(m) = &mut this.memory_gallery_modal {
                                    m.context_menu = Some((item, pos));
                                }
                                cx.notify();
                            }
                            GalleryContextAction::CloseMenu => {
                                if let Some(m) = &mut this.memory_gallery_modal
                                    && m.context_menu.is_some()
                                {
                                    m.context_menu = None;
                                    cx.notify();
                                }
                            }
                            GalleryContextAction::ShareCopyImage(item) => {
                                if let Some(m) = &mut this.memory_gallery_modal {
                                    m.context_menu = None;
                                }
                                this.copy_gallery_image_to_clipboard(&item, cx);
                            }
                            GalleryContextAction::SaveImageAs(item) => {
                                if let Some(m) = &mut this.memory_gallery_modal {
                                    m.context_menu = None;
                                }
                                this.save_gallery_image_as(item, cx);
                            }
                            GalleryContextAction::RevealInExplorer(item) => {
                                if let Some(m) = &mut this.memory_gallery_modal {
                                    m.context_menu = None;
                                }
                                this.reveal_gallery_image(&item, cx);
                            }
                            GalleryContextAction::OpenNote(path) => {
                                this.memory_gallery_modal = None;
                                this.open_card_path(path, window, cx);
                            }
                        });
                    }),
                    on_clear_filter: Box::new(move |_, cx| {
                        vm_clear.update(cx, |this, cx| {
                            if let Some(m) = &mut this.memory_gallery_modal {
                                m.filter.clear();
                                m.context_menu = None;
                                m.lightbox_index = None;
                            }
                            cx.notify();
                        });
                    }),
                    on_key_down: Box::new(move |ev, window, cx| {
                        vm_key.update(cx, |this, cx| {
                            if ev.keystroke.key == "escape" {
                                cx.stop_propagation();
                                if let Some(m) = &mut this.memory_gallery_modal
                                    && m.context_menu.is_some()
                                {
                                    m.context_menu = None;
                                } else if let Some(m) = &mut this.memory_gallery_modal
                                    && m.lightbox_index.is_some()
                                {
                                    m.lightbox_index = None;
                                } else {
                                    this.memory_gallery_modal = None;
                                    this.focus_active_content(window, cx);
                                }
                                cx.notify();
                                return;
                            }
                            if ev.keystroke.key == "backspace"
                                && let Some(m) = &mut this.memory_gallery_modal
                            {
                                m.filter.pop();
                                m.lightbox_index = None;
                                cx.stop_propagation();
                                cx.notify();
                                return;
                            }
                            if !ev.keystroke.modifiers.control
                                && !ev.keystroke.modifiers.platform
                                && !ev.keystroke.modifiers.alt
                                && let Some(ch) = ev.keystroke.key_char.as_deref()
                                && !ch.chars().any(char::is_control)
                                && let Some(m) = &mut this.memory_gallery_modal
                            {
                                m.filter.push_str(ch);
                                m.lightbox_index = None;
                                cx.stop_propagation();
                                cx.notify();
                            }
                        });
                    }),
                },
            ));
        }

        if let Some(modal) = self.pending_modal.clone() {
            let view = view_handle.clone();
            let modal_el = match modal {
                PendingModal::CloseDirtyTab {
                    tab_id,
                    title,
                    close_window_after,
                } => {
                    let v1 = view.clone();
                    let v2 = view.clone();
                    let v3 = view;
                    confirm_modal(
                        format!("Save changes to \"{title}\"?"),
                        "Your unsaved Markdown edits will be lost if you close without saving."
                            .to_owned(),
                        "Save",
                        "Don't Save",
                        &theme,
                        move |window, cx| {
                            v1.update(cx, |this, cx| {
                                this.pending_modal = None;
                                this.save_tab(tab_id, false, close_window_after, window, cx);
                            });
                        },
                        move |window, cx| {
                            v2.update(cx, |this, cx| {
                                this.pending_modal = None;
                                this.force_close_tab(tab_id, close_window_after, window, cx);
                            });
                        },
                        move |_, cx| {
                            v3.update(cx, |this, cx| {
                                this.pending_modal = None;
                                cx.notify();
                            });
                        },
                    )
                }
                PendingModal::OverwriteModified { tab_id, path } => {
                    let v1 = view.clone();
                    let v2 = view.clone();
                    let v3 = view;
                    confirm_modal(
                        "File changed on disk".to_owned(),
                        format!(
                            "\"{}\" was modified externally. Overwrite it with your current Note?",
                            path.display()
                        ),
                        "Overwrite",
                        "Cancel",
                        &theme,
                        move |window, cx| {
                            v1.update(cx, |this, cx| {
                                this.pending_modal = None;
                                this.save_tab(tab_id, true, false, window, cx);
                            });
                        },
                        move |_, cx| {
                            v2.update(cx, |this, cx| {
                                this.pending_modal = None;
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            v3.update(cx, |this, cx| {
                                this.pending_modal = None;
                                cx.notify();
                            });
                        },
                    )
                }
                PendingModal::ClosingSync => {
                    let v_cancel = view;
                    confirm_modal(
                        "Syncing before closing…".to_owned(),
                        "Pushing your saved notes to GitHub before shutting down.".to_owned(),
                        "Syncing…",
                        "Cancel",
                        &theme,
                        |_, _| {},
                        move |_, cx| {
                            v_cancel.update(cx, |this, cx| {
                                this.pending_modal = None;
                                cx.notify();
                            });
                        },
                        |_, _| {},
                    )
                }
                PendingModal::CloseOfflinePrompt { reason } => {
                    let v_retry = view.clone();
                    let v_offline = view.clone();
                    let v_cancel = view;
                    confirm_modal(
                        "Could not sync to GitHub".to_owned(),
                        format!(
                            "{reason} Your commit is saved locally and will sync automatically once internet returns."
                        ),
                        "Retry Sync",
                        "Close Offline",
                        &theme,
                        move |window, cx| {
                            v_retry.update(cx, |this, cx| {
                                this.start_close_sync_flush(window, cx);
                            });
                        },
                        move |window, cx| {
                            v_offline.update(cx, |this, cx| {
                                this.pending_modal = None;
                                this.close_sync_bypassed = true;
                                this.allow_close = true;
                                window.remove_window();
                                cx.notify();
                            });
                        },
                        move |_, cx| {
                            v_cancel.update(cx, |this, cx| {
                                this.pending_modal = None;
                                cx.notify();
                            });
                        },
                    )
                }
                PendingModal::EmptyJournalPrompt {
                    target_date,
                    target_week_anchor,
                } => {
                    let v_save = view.clone();
                    let v_discard = view.clone();
                    let v_cancel = view;
                    confirm_modal(
                        "Empty daily journal".to_owned(),
                        "No notes or mood were added for this date. Save it anyway or discard it?"
                            .to_owned(),
                        "Save",
                        "Discard",
                        &theme,
                        move |window, cx| {
                            v_save.update(cx, |this, cx| {
                                this.pending_modal = None;
                                this.journal_explicitly_kept = true;
                                this.write_active_journal_file(true, cx);
                                this.journal.week_anchor = target_week_anchor;
                                this.load_journal_for_date(target_date, window, cx);
                            });
                        },
                        move |window, cx| {
                            v_discard.update(cx, |this, cx| {
                                this.pending_modal = None;
                                let base = journal_base_folder(&cx.global::<Config>().sync);
                                let _ = discard_empty_journal(&base, this.journal.selected_date);
                                this.journal_note = None;
                                this.journal_editor = None;
                                this.journal_mood = None;
                                this.refresh_sidebar_entries(cx);
                                this.journal.week_anchor = target_week_anchor;
                                this.load_journal_for_date(target_date, window, cx);
                            });
                        },
                        move |_, cx| {
                            v_cancel.update(cx, |this, cx| {
                                this.pending_modal = None;
                                cx.notify();
                            });
                        },
                    )
                }
            };
            root = root.child(modal_el);
        }

        if let Some(settings_state) = &self.settings_modal {
            let cfg_snap = cx.global::<Config>().0.clone();
            let fonts_snap = self.format_toolbar.fonts_list(window);
            let trash_len = self.trash_items.len();

            let vs_close = view_handle.clone();
            let vs_cat = view_handle.clone();
            let vs_theme = view_handle.clone();
            let vs_font = view_handle.clone();
            let vs_size = view_handle.clone();
            let vs_tc = view_handle.clone();
            let vs_acc = view_handle.clone();
            let vs_tab = view_handle.clone();
            let vs_rem_t = view_handle.clone();
            let vs_rem_h = view_handle.clone();
            let vs_rem_m = view_handle.clone();
            let vs_zip = view_handle.clone();
            let vs_trash = view_handle.clone();
            let vs_key = view_handle.clone();
            let vs_upd_check = view_handle.clone();
            let vs_upd_auto = view_handle.clone();
            let vs_upd_launch = view_handle.clone();

            let va_save = view_handle.clone();
            let va_toggle = view_handle.clone();
            let va_idle = view_handle.clone();
            let va_lock_now = view_handle.clone();
            let va_clear = view_handle.clone();

            let v_folder = view_handle.clone();
            let v_select = view_handle.clone();
            let v_paste = view_handle.clone();
            let v_find = view_handle.clone();
            let v_pick = view_handle.clone();
            let v_pat = view_handle.clone();
            let v_sync = view_handle.clone();
            let v_disc = view_handle.clone();

            let settings_actions = SettingsModalActions {
                on_close: Box::new(move |window, cx| {
                    vs_close.update(cx, |this, cx| this.close_settings_modal(window, cx));
                }),
                on_select_category: Rc::new(move |cat, window, cx| {
                    vs_cat.update(cx, |this, cx| {
                        if let Some(s) = &mut this.settings_modal {
                            s.active_category = cat;
                            window.focus(&s.focus, cx);
                        }
                        cx.notify();
                    });
                }),
                on_toggle_theme: Box::new(move |window, cx| {
                    vs_theme.update(cx, |this, cx| {
                        this.on_toggle_theme(&ToggleTheme, window, cx);
                    });
                }),
                on_set_default_font: Arc::new(move |font_name, _w, cx| {
                    vs_font.update(cx, |_this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.editor_font_family = font_name;
                            cfg.persist();
                        });
                        cx.notify();
                    });
                }),
                on_set_default_size: Arc::new(move |size_px, _w, cx| {
                    vs_size.update(cx, |_this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.editor_font_size = size_px;
                            cfg.editor_line_height = (size_px * 1.55).round().max(20.0);
                            cfg.persist();
                        });
                        cx.notify();
                    });
                }),
                on_set_default_text_color: Arc::new(move |hex_opt, _w, cx| {
                    vs_tc.update(cx, |_this, cx| {
                        let stored = cx.update_global::<Config, _>(|cfg, _| {
                            cfg.editor_text_color = hex_opt;
                            cfg.persist();
                            cfg.0.clone()
                        });
                        cx.set_global(Theme::with_config(&stored));
                        cx.notify();
                    });
                }),
                on_set_default_accent_color: Arc::new(move |hex_opt, _w, cx| {
                    vs_acc.update(cx, |_this, cx| {
                        let stored = cx.update_global::<Config, _>(|cfg, _| {
                            cfg.editor_accent_color = hex_opt;
                            cfg.persist();
                            cfg.0.clone()
                        });
                        cx.set_global(Theme::with_config(&stored));
                        cx.notify();
                    });
                }),
                on_set_tab_size: Rc::new(move |tab_size, _w, cx| {
                    vs_tab.update(cx, |_this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.tab_size = tab_size;
                            cfg.persist();
                        });
                        cx.notify();
                    });
                }),
                on_toggle_daily_reminder: Box::new(move |_, cx| {
                    vs_rem_t.update(cx, |this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.daily_reminder.enabled = !cfg.daily_reminder.enabled;
                            cfg.persist();
                        });
                        this.refresh_sidebar_entries(cx);
                        cx.notify();
                    });
                }),
                on_step_reminder_hour: Rc::new(move |delta, _, cx| {
                    vs_rem_h.update(cx, |this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            let cur = cfg.daily_reminder.hour as isize;
                            cfg.daily_reminder.hour = (cur + delta).rem_euclid(24) as u8;
                            cfg.persist();
                        });
                        this.refresh_sidebar_entries(cx);
                        cx.notify();
                    });
                }),
                on_set_reminder_minute: Rc::new(move |min, _, cx| {
                    vs_rem_m.update(cx, |this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.daily_reminder.minute = min;
                            cfg.persist();
                        });
                        this.refresh_sidebar_entries(cx);
                        cx.notify();
                    });
                }),
                on_export_workspace_zip: Box::new(move |_, cx| {
                    vs_zip.update(cx, |this, cx| {
                        this.export_workspace_backup_zip(cx);
                    });
                }),
                on_empty_trash: Box::new(move |_, cx| {
                    vs_trash.update(cx, |this, cx| {
                        let base = journal_base_folder(&cx.global::<Config>().sync);
                        match empty_trash(&base) {
                            Ok(n) => {
                                this.refresh_sidebar_entries(cx);
                                this.toast_message =
                                    Some(format!("Deleted {n} trashed item(s) forever."));
                                cx.notify();
                            }
                            Err(err) => {
                                this.toast_message = Some(err.to_string());
                                cx.notify();
                            }
                        }
                    });
                }),
                on_check_for_updates: Box::new(move |window, cx| {
                    vs_upd_check.update(cx, |this, cx| {
                        this.start_update_check(true, window, cx);
                    });
                }),
                on_toggle_check_updates_on_startup: Box::new(move |_, cx| {
                    vs_upd_auto.update(cx, |_this, cx| {
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.check_updates_on_startup = !cfg.check_updates_on_startup;
                            cfg.persist();
                        });
                        cx.notify();
                    });
                }),
                on_toggle_launch_on_startup: Box::new(move |_, cx| {
                    vs_upd_launch.update(cx, |this, cx| {
                        let next = !cx.global::<Config>().launch_on_startup;
                        let mut applied = next;
                        let mut err_msg = None;
                        if let Some(exe) = current_exe_path() {
                            if let Err(err) = apply_startup_launch(next, &exe) {
                                applied = !next;
                                err_msg = Some(err);
                            }
                        } else if next {
                            applied = false;
                            err_msg = Some("Could not find the FOLIO executable path.".to_owned());
                        }
                        cx.update_global::<Config, _>(|cfg, _| {
                            cfg.startup_prompt_answered = true;
                            cfg.launch_on_startup = applied;
                            cfg.persist();
                        });
                        if let Some(err) = err_msg {
                            this.toast_message = Some(err);
                        }
                        cx.notify();
                    });
                }),
                app_lock: AppLockSettingsActions {
                    on_save_pin: Box::new(move |_, cx| {
                        va_save.update(cx, |this, cx| {
                            let Some(s) = &mut this.settings_modal else {
                                return;
                            };
                            let pin = s.app_lock.pin_input.clone();
                            let idle_m = s.app_lock.idle_minutes;
                            let mut res = Ok(());
                            cx.update_global::<Config, _>(|cfg, _| {
                                if let Err(e) = set_app_pin(&mut cfg.app_lock, &pin) {
                                    res = Err(e.to_string());
                                } else {
                                    cfg.app_lock.idle_lock_minutes = idle_m;
                                    cfg.persist();
                                }
                            });
                            match res {
                                Ok(()) => {
                                    if let Some(s) = &mut this.settings_modal {
                                        s.app_lock.pin_input.clear();
                                        s.app_lock.error = None;
                                    }
                                    this.toast_message = Some("App Lock PIN enabled.".to_owned());
                                }
                                Err(msg) => {
                                    if let Some(s) = &mut this.settings_modal {
                                        s.app_lock.error = Some(msg);
                                    }
                                }
                            }
                            cx.notify();
                        });
                    }),
                    on_toggle_enabled: Rc::new(move |next_en, _, cx| {
                        va_toggle.update(cx, |_this, cx| {
                            cx.update_global::<Config, _>(|cfg, _| {
                                if cfg.app_lock.pin_hash_b64.is_some() {
                                    cfg.app_lock.enabled = next_en;
                                    cfg.persist();
                                }
                            });
                            cx.notify();
                        });
                    }),
                    on_set_idle_minutes: Rc::new(move |mins, _, cx| {
                        va_idle.update(cx, |this, cx| {
                            if let Some(s) = &mut this.settings_modal {
                                s.app_lock.idle_minutes = mins;
                            }
                            cx.update_global::<Config, _>(|cfg, _| {
                                cfg.app_lock.idle_lock_minutes = mins;
                                cfg.persist();
                            });
                            cx.notify();
                        });
                    }),
                    on_lock_now: Box::new(move |window, cx| {
                        va_lock_now.update(cx, |this, cx| {
                            this.engage_app_lock(window, cx);
                        });
                    }),
                    on_clear_pin: Box::new(move |_, cx| {
                        va_clear.update(cx, |this, cx| {
                            cx.update_global::<Config, _>(|cfg, _| {
                                clear_app_pin(&mut cfg.app_lock);
                                cfg.persist();
                            });
                            this.toast_message = Some("App Lock PIN removed.".to_owned());
                            cx.notify();
                        });
                    }),
                },
                sync: SyncModalActions {
                    on_choose_folder: Box::new(move |_window, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions {
                            files: false,
                            directories: true,
                            multiple: false,
                            prompt: Some("Choose local SyncFolder".into()),
                        });
                        let view = v_folder.clone();
                        cx.spawn(async move |cx| {
                            if let Ok(Ok(Some(paths))) = rx.await
                                && let Some(dir) = paths.into_iter().next()
                            {
                                view.update(cx, |this, cx| {
                                    if let Some(s) = &mut this.settings_modal {
                                        s.sync.sync_folder = dir;
                                    }
                                    cx.notify();
                                });
                            }
                        })
                        .detach();
                    }),
                    on_select_field: Arc::new(move |field, window, cx| {
                        v_select.update(cx, |this, cx| {
                            if let Some(s) = &mut this.settings_modal {
                                s.sync.active_field = Some(field);
                                window.focus(&s.focus, cx);
                            }
                            cx.notify();
                        });
                    }),
                    on_paste_field: Arc::new(move |field, _window, cx| {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            let cleaned = text.trim().to_owned();
                            v_paste.update(cx, |this, cx| {
                                if let Some(s) = &mut this.settings_modal {
                                    match field {
                                        ModalField::RepoName => s.sync.repo_name = cleaned,
                                        ModalField::PatToken => s.sync.pat_input = cleaned,
                                    }
                                }
                                cx.notify();
                            });
                        }
                    }),
                    on_find_repos: Box::new(move |window, cx| {
                        v_find.update(cx, |this, cx| this.find_repos_from_modal(window, cx));
                    }),
                    on_pick_repo: Arc::new(move |repo_name, _window, cx| {
                        v_pick.update(cx, |this, cx| {
                            if let Some(s) = &mut this.settings_modal {
                                s.sync.repo_name = repo_name;
                                s.sync.error_message = None;
                            }
                            cx.notify();
                        });
                    }),
                    on_connect_pat: Box::new(move |window, cx| {
                        v_pat.update(cx, |this, cx| this.connect_pat_from_modal(window, cx));
                    }),
                    on_sync_now: Box::new(move |window, cx| {
                        v_sync.update(cx, |this, cx| this.trigger_manual_sync(window, cx));
                    }),
                    on_disconnect: Box::new(move |window, cx| {
                        v_disc.update(cx, |this, cx| this.disconnect_from_modal(window, cx));
                    }),
                },
                on_key_down: Box::new(move |ev, window, cx| {
                    cx.stop_propagation();
                    vs_key.update(cx, |this, cx| {
                        if ev.keystroke.key == "escape" {
                            this.close_settings_modal(window, cx);
                            return;
                        }
                        if let Some(s) = &mut this.settings_modal
                            && s.handle_key_down(ev)
                        {
                            cx.notify();
                        }
                    });
                }),
            };

            root = root.child(render_settings_modal(
                settings_state,
                &cfg_snap,
                &fonts_snap,
                &self.sync_status,
                trash_len,
                &self.update_status,
                &theme,
                settings_actions,
            ));
        }

        if let Some(pal_state) = &self.command_palette {
            let entries = self.palette_entries_for_workspace();
            let filtered = filter_palette_entries(&entries, &pal_state.query);
            let vp_close = view_handle.clone();
            let vp_exec = view_handle.clone();
            let vp_key = view_handle.clone();
            let filtered_for_key = filtered.clone();
            root = root.child(render_command_palette(
                pal_state,
                &filtered,
                &theme,
                CommandPaletteActions {
                    on_close: Box::new(move |window, cx| {
                        vp_close.update(cx, |this, cx| {
                            this.command_palette = None;
                            this.focus_active_content(window, cx);
                            cx.notify();
                        });
                    }),
                    on_execute: Rc::new(move |entry, window, cx| {
                        let e = entry.clone();
                        vp_exec.update(cx, |this, cx| {
                            this.execute_palette_entry(&e, window, cx);
                        });
                    }),
                    on_key_down: Box::new(move |ev, window, cx| {
                        let items = filtered_for_key.clone();
                        vp_key.update(cx, |this, cx| {
                            let outcome = if let Some(pal) = &mut this.command_palette {
                                pal.handle_key_down(ev, items.len())
                            } else {
                                PaletteKeyOutcome::Ignored
                            };
                            match outcome {
                                PaletteKeyOutcome::Close => {
                                    this.command_palette = None;
                                    this.focus_active_content(window, cx);
                                    cx.notify();
                                }
                                PaletteKeyOutcome::ExecuteSelected => {
                                    if let Some(pal) = &this.command_palette
                                        && let Some(sel) = items.get(pal.selected_index.min(items.len().saturating_sub(1)))
                                    {
                                        let entry = sel.clone();
                                        this.execute_palette_entry(&entry, window, cx);
                                    }
                                }
                                PaletteKeyOutcome::Updated => cx.notify(),
                                PaletteKeyOutcome::Ignored => {}
                            }
                        });
                    }),
                },
            ));
        }

        if self.startup_launch_prompt && self.app_lock_prompt.is_none() {
            root = root.child(render_startup_launch_prompt(
                &theme,
                StartupLaunchPromptActions {
                    on_enable: Box::new(move |window, cx| {
                        vas_yes.update(cx, |this, cx| {
                            this.answer_startup_prompt(true, window, cx);
                        });
                    }),
                    on_disable: Box::new(move |window, cx| {
                        vas_no.update(cx, |this, cx| {
                            this.answer_startup_prompt(false, window, cx);
                        });
                    }),
                },
            ));
        }

        if let Some(al_prompt) = &self.app_lock_prompt {
            let v_dig = view_handle.clone();
            let v_bs = view_handle.clone();
            let v_sub = view_handle.clone();
            let v_key = view_handle.clone();
            root = root.child(render_app_lock_overlay(
                al_prompt,
                &theme,
                AppLockOverlayActions {
                    on_digit: Rc::new(move |ch, _, cx| {
                        v_dig.update(cx, |this, cx| {
                            if let Some(p) = &mut this.app_lock_prompt
                                && p.pin_input.len() < 16
                            {
                                p.pin_input.push(ch);
                                p.error = None;
                            }
                            cx.notify();
                        });
                    }),
                    on_backspace: Box::new(move |_, cx| {
                        v_bs.update(cx, |this, cx| {
                            if let Some(p) = &mut this.app_lock_prompt {
                                p.pin_input.pop();
                                p.error = None;
                            }
                            cx.notify();
                        });
                    }),
                    on_submit: Box::new(move |window, cx| {
                        v_sub.update(cx, |this, cx| {
                            this.submit_app_lock_pin(window, cx);
                        });
                    }),
                    on_key_down: Box::new(move |ev, window, cx| {
                        v_key.update(cx, |this, cx| {
                            if ev.keystroke.key == "enter" {
                                this.submit_app_lock_pin(window, cx);
                                return;
                            }
                            if let Some(p) = &mut this.app_lock_prompt
                                && p.handle_key_down(ev)
                            {
                                cx.notify();
                            }
                        });
                    }),
                },
            ));
        }

        root
    }
}

fn image_format_for_path(path: &Path) -> ImageFormat {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => ImageFormat::Jpeg,
        Some("gif") => ImageFormat::Gif,
        Some("webp") => ImageFormat::Webp,
        Some("svg") => ImageFormat::Svg,
        _ => ImageFormat::Png,
    }
}

fn xml_escape_toast(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn build_windows_toast_script(title: &str, body: &str) -> String {
    let ps_title = xml_escape_toast(title).replace('\'', "''");
    let ps_body = xml_escape_toast(body).replace('\'', "''");
    format!(
        "$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime];\
$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime];\
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument;\
$xml.LoadXml('<toast><visual><binding template=\"ToastText02\"><text id=\"1\">{ps_title}</text><text id=\"2\">{ps_body}</text></binding></visual></toast>');\
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml);\
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\\WindowsPowerShell\\v1.0\\powershell.exe').Show($toast)"
    )
}

fn dispatch_windows_toast_notification(title: &str, body: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = build_windows_toast_script(title, body);
        std::thread::spawn(move || {
            let _ = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        });
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (title, body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_layout_enforces_zen_mode_and_viewport_breakpoints() {
        let full = compute_pane_layout(1440.0, false, true, true, true);
        assert_eq!(
            full,
            ResponsivePaneVisibility {
                show_sidebar: true,
                show_note_list: true,
                show_properties: true,
                show_chrome: true,
            }
        );

        let medium = compute_pane_layout(1100.0, false, true, true, true);
        assert_eq!(
            medium,
            ResponsivePaneVisibility {
                show_sidebar: true,
                show_note_list: false,
                show_properties: true,
                show_chrome: true,
            }
        );

        let compact = compute_pane_layout(800.0, false, true, true, true);
        assert_eq!(
            compact,
            ResponsivePaneVisibility {
                show_sidebar: false,
                show_note_list: false,
                show_properties: false,
                show_chrome: true,
            }
        );

        let zen = compute_pane_layout(1440.0, true, true, true, true);
        assert_eq!(
            zen,
            ResponsivePaneVisibility {
                show_sidebar: false,
                show_note_list: false,
                show_properties: false,
                show_chrome: false,
            }
        );
    }

    #[test]
    fn windows_toast_script_escapes_xml_and_quotes() {
        let script = build_windows_toast_script("FOLIO's Reminder", "Pay <tax> & rent");
        assert!(script.contains("FOLIO&apos;s Reminder"));
        assert!(script.contains("Pay &lt;tax&gt; &amp; rent"));
        assert!(script.contains("ToastNotificationManager"));
    }

    #[test]
    fn image_format_for_path_maps_extensions() {
        assert_eq!(image_format_for_path(Path::new("a/b.png")), ImageFormat::Png);
        assert_eq!(image_format_for_path(Path::new("a/b.JPG")), ImageFormat::Jpeg);
        assert_eq!(image_format_for_path(Path::new("a/b.jpeg")), ImageFormat::Jpeg);
        assert_eq!(image_format_for_path(Path::new("a/b.gif")), ImageFormat::Gif);
        assert_eq!(image_format_for_path(Path::new("a/b.webp")), ImageFormat::Webp);
    }
}

