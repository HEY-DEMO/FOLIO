use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::app::journal::default_notes_folder;
use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::storage::config_store::{DEFAULT_SYNC_REPO_NAME, SyncConfig};

use super::primitives::modal_button;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalField {
    RepoName,
    PatToken,
}

#[derive(Clone, Debug)]
pub struct SyncModalState {
    pub focus_handle: FocusHandle,
    pub sync_folder: PathBuf,
    pub repo_name: String,
    pub pat_input: String,
    pub discovered_owner: Option<String>,
    pub accessible_repos: Vec<String>,
    pub active_field: Option<ModalField>,
    pub busy: bool,
    pub error_message: Option<String>,
}

impl SyncModalState {
    pub fn from_config(config: &SyncConfig, cx: &mut App) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            sync_folder: config
                .sync_folder
                .clone()
                .unwrap_or_else(default_notes_folder),
            repo_name: if config.repo_name.is_empty() {
                DEFAULT_SYNC_REPO_NAME.to_owned()
            } else {
                config.repo_name.clone()
            },
            pat_input: String::new(),
            discovered_owner: None,
            accessible_repos: Vec::new(),
            active_field: Some(ModalField::PatToken),
            busy: false,
            error_message: None,
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        let Some(field) = self.active_field else {
            return false;
        };
        let target = match field {
            ModalField::RepoName => &mut self.repo_name,
            ModalField::PatToken => &mut self.pat_input,
        };
        if event.keystroke.key == "backspace" {
            target.pop();
            return true;
        }
        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && !ch.chars().any(char::is_control)
        {
            target.push_str(ch);
            return true;
        }
        false
    }
}

pub type ModalActionCallback = Box<dyn Fn(&mut Window, &mut App)>;
pub type ModalFieldCallback = Arc<dyn Fn(ModalField, &mut Window, &mut App)>;
pub type ModalPickRepoCallback = Arc<dyn Fn(String, &mut Window, &mut App)>;
pub type ModalKeyCallback = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct SyncModalActions {
    pub on_choose_folder: ModalActionCallback,
    pub on_select_field: ModalFieldCallback,
    pub on_paste_field: ModalFieldCallback,
    pub on_find_repos: ModalActionCallback,
    pub on_pick_repo: ModalPickRepoCallback,
    pub on_connect_pat: ModalActionCallback,
    pub on_sync_now: ModalActionCallback,
    pub on_disconnect: ModalActionCallback,
    pub on_close: ModalActionCallback,
    pub on_key_down: ModalKeyCallback,
}

fn masked_token(token: &str) -> String {
    if token.is_empty() {
        "Paste PAT (ghp_... or github_pat_...)".to_owned()
    } else {
        "•".repeat(token.chars().count().min(32))
    }
}

#[allow(clippy::too_many_arguments)]
fn editable_row(
    id: impl Into<ElementId>,
    paste_id: impl Into<ElementId>,
    label: &str,
    display_value: String,
    is_active: bool,
    field: ModalField,
    theme: &Theme,
    on_select: ModalFieldCallback,
    on_paste: ModalFieldCallback,
) -> AnyElement {
    let border = if is_active {
        theme.accent_primary
    } else {
        theme.border_hairline
    };
    let hover = theme.bg_tab_hover;
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(theme.text_secondary)
                .child(label.to_owned()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .id(id)
                        .flex_1()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(border)
                        .text_size(px(12.5))
                        .text_color(theme.text_primary)
                        .truncate()
                        .cursor_text()
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            on_select(field, window, cx);
                        })
                        .child(display_value),
                )
                .child(
                    div()
                        .id(paste_id)
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(theme.bg_tab_active)
                        .border_1()
                        .border_color(theme.border_hairline)
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            on_paste(field, window, cx);
                        })
                        .child("Paste"),
                ),
        )
        .into_any_element()
}

pub fn render_sync_modal(
    state: &SyncModalState,
    config: &SyncConfig,
    sync_status: &SyncStatus,
    theme: &Theme,
    actions: SyncModalActions,
) -> AnyElement {
    let connected_user = config.github_username.clone();
    let hover = theme.bg_tab_hover;

    let mut card = div()
        .id("sync-modal-card")
        .track_focus(&state.focus_handle)
        .w(px(460.0))
        .p(px(20.0))
        .rounded(px(10.0))
        .bg(theme.bg_chrome)
        .border_1()
        .border_color(theme.border_hairline)
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .on_key_down(move |ev, window, cx| (actions.on_key_down)(ev, window, cx))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.5))
                        .text_color(theme.text_primary)
                        .child("GitHub Note Sync"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child(if connected_user.is_some() {
                            "Connected"
                        } else {
                            "Not connected"
                        }),
                ),
        );

    if let Some(username) = connected_user {
        let repo_full = format!("{username}/{}", config.repo_name);
        let folder_str = config
            .sync_folder
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| state.sync_folder.display().to_string());
        let status_line = match sync_status {
            SyncStatus::Synced => "Up to date".to_owned(),
            SyncStatus::Syncing => "Syncing…".to_owned(),
            SyncStatus::PendingLocal => "Local saves pending sync".to_owned(),
            SyncStatus::OfflinePending => "Offline — local commit queued".to_owned(),
            SyncStatus::Conflict { count } => format!("{count} conflict copy file(s) created"),
            SyncStatus::Error(err) => format!("Error: {err}"),
            SyncStatus::NotConnected => "Not connected".to_owned(),
        };

        card = card
            .child(info_row("Account", format!("@{username}"), theme))
            .child(info_row("Private Repo", repo_full, theme))
            .child(info_row("SyncFolder", folder_str, theme))
            .child(info_row("Status", status_line, theme));

        if let Some(err) = &state.error_message {
            card = card.child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.status_error)
                    .child(err.clone()),
            );
        }

        card = card.child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .pt(px(6.0))
                .child(modal_button(
                    "sync-disconnect-btn",
                    "Disconnect",
                    false,
                    theme.bg_tab_active,
                    hover,
                    theme.status_error,
                    theme.border_hairline,
                    move |w, cx| (actions.on_disconnect)(w, cx),
                ))
                .child(modal_button(
                    "sync-close-btn",
                    "Close",
                    false,
                    theme.bg_tab_active,
                    hover,
                    theme.text_secondary,
                    theme.border_hairline,
                    move |w, cx| (actions.on_close)(w, cx),
                ))
                .child(modal_button(
                    "sync-now-btn",
                    if state.busy { "Syncing…" } else { "Sync Now" },
                    true,
                    theme.accent_primary,
                    theme.accent_primary,
                    gpui::rgb(0x111115).into(),
                    theme.accent_primary,
                    move |w, cx| (actions.on_sync_now)(w, cx),
                )),
        );
    } else {
        let on_select = actions.on_select_field;
        let on_paste = actions.on_paste_field;
        let folder_display = state.sync_folder.display().to_string();

        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child("Local SyncFolder"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_size(px(12.5))
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(folder_display),
                        )
                        .child(modal_button(
                            "choose-sync-folder",
                            "Browse…",
                            false,
                            theme.bg_tab_active,
                            hover,
                            theme.text_primary,
                            theme.border_hairline,
                            move |w, cx| (actions.on_choose_folder)(w, cx),
                        )),
                ),
        );

        let repo_display = if state.repo_name.is_empty() {
            DEFAULT_SYNC_REPO_NAME.to_owned()
        } else {
            state.repo_name.clone()
        };
        card = card.child(editable_row(
            "field-repo-name",
            "paste-repo-name",
            "Private Repo Name",
            repo_display,
            state.active_field == Some(ModalField::RepoName),
            ModalField::RepoName,
            theme,
            on_select.clone(),
            on_paste.clone(),
        ));

        card = card
            .child(editable_row(
                "field-pat-token",
                "paste-pat-token",
                "GitHub Personal Access Token",
                masked_token(&state.pat_input),
                state.active_field == Some(ModalField::PatToken),
                ModalField::PatToken,
                theme,
                on_select,
                on_paste,
            ))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_secondary)
                    .child(
                        "Uses an existing private repo if found, otherwise creates one privately. \
                        Fine-grained PATs need Administration (Read & write) to create repos, or \
                        Contents (Read & write) for an existing repo.",
                    ),
            );

        if !state.accessible_repos.is_empty() {
            let pick_cb = actions.on_pick_repo;
            let owner_label = state
                .discovered_owner
                .as_deref()
                .map(|o| format!("Private repos for @{o}:"))
                .unwrap_or_else(|| "Detected private repos:".to_owned());
            let mut chips = div().flex().flex_wrap().gap(px(6.0));
            for (idx, repo) in state.accessible_repos.iter().enumerate() {
                let selected = repo.eq_ignore_ascii_case(state.repo_name.trim());
                let repo_pick = repo.clone();
                let cb = pick_cb.clone();
                chips = chips.child(
                    div()
                        .id(("pick-repo-chip", idx))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(if selected {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .bg(if selected {
                            theme.bg_tab_active
                        } else {
                            theme.bg_canvas
                        })
                        .text_size(px(11.5))
                        .text_color(if selected {
                            theme.accent_primary
                        } else {
                            theme.text_primary
                        })
                        .cursor_pointer()
                        .on_click(move |_, w, cx| cb(repo_pick.clone(), w, cx))
                        .child(repo.clone()),
                );
            }
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.text_secondary)
                            .child(owner_label),
                    )
                    .child(chips),
            );
        }

        if let Some(err) = &state.error_message {
            card = card.child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.status_error)
                    .child(err.clone()),
            );
        }

        card = card.child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .pt(px(6.0))
                .child(modal_button(
                    "sync-cancel-btn",
                    "Cancel",
                    false,
                    theme.bg_tab_active,
                    hover,
                    theme.text_secondary,
                    theme.border_hairline,
                    move |w, cx| (actions.on_close)(w, cx),
                ))
                .child(modal_button(
                    "sync-find-repos-btn",
                    if state.busy { "Checking…" } else { "Find Repos" },
                    false,
                    theme.bg_tab_active,
                    hover,
                    theme.text_primary,
                    theme.border_hairline,
                    move |w, cx| (actions.on_find_repos)(w, cx),
                ))
                .child(modal_button(
                    "sync-connect-pat-btn",
                    if state.busy {
                        "Connecting…"
                    } else {
                        "Connect Token"
                    },
                    true,
                    theme.accent_primary,
                    theme.accent_primary,
                    gpui::rgb(0x111115).into(),
                    theme.accent_primary,
                    move |w, cx| (actions.on_connect_pat)(w, cx),
                )),
        );
    }

    div()
        .id("sync-modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.bg_modal_backdrop)
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(card)
        .into_any_element()
}

fn info_row(label: &str, value: String, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(2.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_secondary)
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.text_primary)
                .truncate()
                .child(value),
        )
}
