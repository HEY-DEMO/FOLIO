use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AnyElement, App, ClipboardItem, ElementId, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::app::journal::default_notes_folder;
use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::storage::config_store::{DEFAULT_SYNC_REPO_NAME, SyncConfig};
use crate::storage::github_api::{DEFAULT_GITHUB_OAUTH_CLIENT_ID, DeviceCodePrompt};

use super::primitives::modal_button;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalField {
    RepoName,
    ClientId,
    PatToken,
}

#[derive(Clone, Debug)]
pub struct SyncModalState {
    pub focus_handle: FocusHandle,
    pub sync_folder: PathBuf,
    pub repo_name: String,
    pub client_id: String,
    pub pat_input: String,
    pub use_pat: bool,
    pub active_field: Option<ModalField>,
    pub device_prompt: Option<DeviceCodePrompt>,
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
            client_id: config
                .oauth_client_id
                .clone()
                .or_else(|| DEFAULT_GITHUB_OAUTH_CLIENT_ID.map(ToOwned::to_owned))
                .unwrap_or_default(),
            pat_input: String::new(),
            use_pat: false,
            active_field: None,
            device_prompt: None,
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
            ModalField::ClientId => &mut self.client_id,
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
pub type ModalKeyCallback = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct SyncModalActions {
    pub on_choose_folder: ModalActionCallback,
    pub on_select_field: ModalFieldCallback,
    pub on_paste_field: ModalFieldCallback,
    pub on_toggle_auth_mode: ModalActionCallback,
    pub on_start_device_flow: ModalActionCallback,
    pub on_connect_pat: ModalActionCallback,
    pub on_sync_now: ModalActionCallback,
    pub on_disconnect: ModalActionCallback,
    pub on_close: ModalActionCallback,
    pub on_key_down: ModalKeyCallback,
}

fn masked_token(token: &str) -> String {
    if token.is_empty() {
        "Paste fine-grained PAT (repo Contents: Read & write)".to_owned()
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

        if state.use_pat {
            card = card.child(editable_row(
                "field-pat-token",
                "paste-pat-token",
                "Fine-Grained Personal Access Token",
                masked_token(&state.pat_input),
                state.active_field == Some(ModalField::PatToken),
                ModalField::PatToken,
                theme,
                on_select.clone(),
                on_paste.clone(),
            ));
        } else {
            let client_display = if state.client_id.is_empty() {
                "Enter or paste GitHub OAuth App Client ID".to_owned()
            } else {
                state.client_id.clone()
            };
            card = card.child(editable_row(
                "field-client-id",
                "paste-client-id",
                "GitHub OAuth App Client ID",
                client_display,
                state.active_field == Some(ModalField::ClientId),
                ModalField::ClientId,
                theme,
                on_select,
                on_paste,
            ));

            if let Some(prompt) = &state.device_prompt {
                let code = prompt.user_code.clone();
                let uri = prompt.verification_uri.clone();
                card = card.child(
                    div()
                        .p(px(12.0))
                        .rounded(px(8.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.accent_primary)
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.text_secondary)
                                .child("Enter this code on GitHub to authorize:"),
                        )
                        .child(
                            div()
                                .text_size(px(18.0))
                                .text_color(theme.accent_primary)
                                .child(code.clone()),
                        )
                        .child(modal_button(
                            "copy-open-github",
                            "Copy Code & Open GitHub",
                            true,
                            theme.accent_primary,
                            theme.accent_primary,
                            gpui::rgb(0x111115).into(),
                            theme.accent_primary,
                            move |_, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                                cx.open_url(&uri);
                            },
                        )),
                );
            }
        }

        if let Some(err) = &state.error_message {
            card = card.child(
                div()
                    .text_size(px(12.0))
                    .text_color(theme.status_error)
                    .child(err.clone()),
            );
        }

        let toggle_label = if state.use_pat {
            "Use OAuth Device Login instead"
        } else {
            "Use a single-repo PAT instead"
        };

        card = card
            .child(
                div()
                    .id("toggle-auth-mode")
                    .text_size(px(12.0))
                    .text_color(theme.accent_primary)
                    .cursor_pointer()
                    .on_click(move |_, w, cx| (actions.on_toggle_auth_mode)(w, cx))
                    .child(toggle_label),
            )
            .child(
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
                    .child(if state.use_pat {
                        modal_button(
                            "sync-connect-pat-btn",
                            if state.busy { "Connecting…" } else { "Connect Token" },
                            true,
                            theme.accent_primary,
                            theme.accent_primary,
                            gpui::rgb(0x111115).into(),
                            theme.accent_primary,
                            move |w, cx| (actions.on_connect_pat)(w, cx),
                        )
                        .into_any_element()
                    } else {
                        modal_button(
                            "sync-connect-oauth-btn",
                            if state.busy {
                                "Waiting for GitHub…"
                            } else {
                                "Connect GitHub"
                            },
                            true,
                            theme.accent_primary,
                            theme.accent_primary,
                            gpui::rgb(0x111115).into(),
                            theme.accent_primary,
                            move |w, cx| (actions.on_start_device_flow)(w, cx),
                        )
                        .into_any_element()
                    }),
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
