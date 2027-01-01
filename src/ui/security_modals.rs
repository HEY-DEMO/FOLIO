use std::rc::Rc;

use gpui::{
    AnyElement, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgb,
};

use crate::app::theme::Theme;
use crate::storage::config_store::AppLockConfig;

pub type SecurityActionCb = Box<dyn Fn(&mut Window, &mut gpui::App)>;
pub type SecurityKeyCb = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut gpui::App)>;
pub type SecurityDigitCb = Rc<dyn Fn(char, &mut Window, &mut gpui::App)>;
pub type SecurityBoolCb = Rc<dyn Fn(bool, &mut Window, &mut gpui::App)>;
pub type SecurityU32Cb = Rc<dyn Fn(u32, &mut Window, &mut gpui::App)>;
pub type NoteLockFieldCb = Rc<dyn Fn(NoteLockField, &mut Window, &mut gpui::App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteLockField {
    Passphrase,
    Confirm,
}

#[derive(Clone, Debug)]
pub struct AppLockPromptState {
    pub focus: FocusHandle,
    pub pin_input: String,
    pub error: Option<String>,
}

impl AppLockPromptState {
    pub fn new(cx: &mut gpui::App) -> Self {
        Self {
            focus: cx.focus_handle(),
            pin_input: String::new(),
            error: None,
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        if event.keystroke.key == "backspace" {
            self.pin_input.pop();
            self.error = None;
            return true;
        }
        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && ch.chars().all(|c| c.is_ascii_alphanumeric())
            && self.pin_input.len() < 16
        {
            self.pin_input.push_str(ch);
            self.error = None;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug)]
pub struct AppLockSettingsModalState {
    pub focus: FocusHandle,
    pub pin_input: String,
    pub idle_minutes: u32,
    pub error: Option<String>,
}

impl AppLockSettingsModalState {
    pub fn new(cfg: &AppLockConfig, cx: &mut gpui::App) -> Self {
        Self {
            focus: cx.focus_handle(),
            pin_input: String::new(),
            idle_minutes: cfg.idle_lock_minutes,
            error: None,
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        if event.keystroke.key == "backspace" {
            self.pin_input.pop();
            self.error = None;
            return true;
        }
        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && ch.chars().all(|c| c.is_ascii_alphanumeric())
            && self.pin_input.len() < 16
        {
            self.pin_input.push_str(ch);
            self.error = None;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug)]
pub struct NoteLockModalState {
    pub is_journal: bool,
    pub focus: FocusHandle,
    pub active_field: NoteLockField,
    pub passphrase: String,
    pub confirm: String,
    pub error: Option<String>,
}

impl NoteLockModalState {
    pub fn new(is_journal: bool, cx: &mut gpui::App) -> Self {
        Self {
            is_journal,
            focus: cx.focus_handle(),
            active_field: NoteLockField::Passphrase,
            passphrase: String::new(),
            confirm: String::new(),
            error: None,
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        if event.keystroke.key == "tab" {
            self.active_field = match self.active_field {
                NoteLockField::Passphrase => NoteLockField::Confirm,
                NoteLockField::Confirm => NoteLockField::Passphrase,
            };
            return true;
        }
        let target = match self.active_field {
            NoteLockField::Passphrase => &mut self.passphrase,
            NoteLockField::Confirm => &mut self.confirm,
        };
        if event.keystroke.key == "backspace" {
            target.pop();
            self.error = None;
            return true;
        }
        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && !ch.chars().any(char::is_control)
        {
            target.push_str(ch);
            self.error = None;
            return true;
        }
        false
    }
}

#[derive(Clone, Debug)]
pub struct LockedNoteUnlockState {
    pub focus: FocusHandle,
    pub passphrase: String,
    pub error: Option<String>,
}

impl LockedNoteUnlockState {
    pub fn new(cx: &mut gpui::App) -> Self {
        Self {
            focus: cx.focus_handle(),
            passphrase: String::new(),
            error: None,
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        if event.keystroke.key == "backspace" {
            self.passphrase.pop();
            self.error = None;
            return true;
        }
        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && !ch.chars().any(char::is_control)
        {
            self.passphrase.push_str(ch);
            self.error = None;
            return true;
        }
        false
    }
}

pub struct AppLockOverlayActions {
    pub on_digit: SecurityDigitCb,
    pub on_backspace: SecurityActionCb,
    pub on_submit: SecurityActionCb,
    pub on_key_down: SecurityKeyCb,
}

pub fn render_app_lock_overlay(
    state: &AppLockPromptState,
    theme: &Theme,
    actions: AppLockOverlayActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let masked = if state.pin_input.is_empty() {
        "Enter PIN (4+ chars)".to_owned()
    } else {
        "•".repeat(state.pin_input.chars().count())
    };

    let mut keypad = div().flex().flex_col().gap(px(8.0));
    let digits = [
        ['1', '2', '3'],
        ['4', '5', '6'],
        ['7', '8', '9'],
    ];
    for (r_idx, row) in digits.iter().enumerate() {
        let mut row_div = div().flex().items_center().justify_center().gap(px(8.0));
        for (c_idx, &ch) in row.iter().enumerate() {
            let on_digit = actions.on_digit.clone();
            row_div = row_div.child(
                div()
                    .id(("applock-digit", r_idx * 3 + c_idx))
                    .w(px(76.0))
                    .h(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.text_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| on_digit(ch, w, cx))
                    .child(ch.to_string()),
            );
        }
        keypad = keypad.child(row_div);
    }
    let on_zero = actions.on_digit;
    let on_bs = actions.on_backspace;
    let on_sub = actions.on_submit;
    keypad = keypad.child(
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("applock-bs")
                    .w(px(76.0))
                    .h(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(14.0))
                    .text_color(theme.text_secondary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| on_bs(w, cx))
                    .child("⌫"),
            )
            .child(
                div()
                    .id("applock-zero")
                    .w(px(76.0))
                    .h(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.text_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| on_zero('0', w, cx))
                    .child("0"),
            )
            .child(
                div()
                    .id("applock-unlock-btn")
                    .w(px(76.0))
                    .h(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.0))
                    .bg(theme.accent_primary)
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(move |_, w, cx| on_sub(w, cx))
                    .child("Unlock"),
            ),
    );

    div()
        .id("app-lock-fullscreen")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.bg_canvas)
        .track_focus(&state.focus)
        .on_key_down(move |ev, w, cx| {
            cx.stop_propagation();
            (actions.on_key_down)(ev, w, cx);
        })
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .child(
            div()
                .w(px(340.0))
                .p(px(24.0))
                .rounded(px(14.0))
                .bg(theme.bg_chrome)
                .border_1()
                .border_color(theme.border_hairline)
                .shadow_lg()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
                .child(div().text_size(px(26.0)).child("🔒"))
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("FOLIO Vault Locked"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_secondary)
                        .text_center()
                        .child("Enter your workspace PIN to view your notes and journals."),
                )
                .child(
                    div()
                        .w_full()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(if state.error.is_some() {
                            rgb(0xef4444).into()
                        } else {
                            theme.accent_primary
                        })
                        .text_center()
                        .text_size(px(16.0))
                        .text_color(if state.pin_input.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .child(masked),
                )
                .when_some(state.error.clone(), |el, err| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0xef4444))
                            .child(err),
                    )
                })
                .child(keypad),
        )
        .into_any_element()
}

pub struct AppLockSettingsActions {
    pub on_close: SecurityActionCb,
    pub on_save_pin: SecurityActionCb,
    pub on_toggle_enabled: SecurityBoolCb,
    pub on_set_idle_minutes: SecurityU32Cb,
    pub on_lock_now: SecurityActionCb,
    pub on_clear_pin: SecurityActionCb,
    pub on_key_down: SecurityKeyCb,
}

pub fn render_app_lock_settings_modal(
    state: &AppLockSettingsModalState,
    cfg: &AppLockConfig,
    theme: &Theme,
    actions: AppLockSettingsActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let has_pin = cfg.pin_hash_b64.is_some();
    let next_enabled = !cfg.enabled;
    let masked = if state.pin_input.is_empty() {
        if has_pin {
            "Type new PIN (4+ chars) to change".to_owned()
        } else {
            "Type new PIN (4+ chars)".to_owned()
        }
    } else {
        "•".repeat(state.pin_input.chars().count())
    };

    let mut idle_row = div().flex().items_center().gap(px(6.0));
    for &(mins, label) in &[(1u32, "1 min"), (5, "5 min"), (15, "15 min"), (0, "Manual")] {
        let selected = state.idle_minutes == mins;
        let on_idle = actions.on_set_idle_minutes.clone();
        idle_row = idle_row.child(
            div()
                .id(("applock-idle", mins))
                .flex_1()
                .py(px(5.0))
                .rounded(px(6.0))
                .bg(if selected {
                    theme.bg_card_selected
                } else {
                    theme.bg_canvas
                })
                .border_1()
                .border_color(if selected {
                    theme.accent_primary
                } else {
                    theme.border_hairline
                })
                .text_center()
                .text_size(px(11.0))
                .text_color(if selected {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                })
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| on_idle(mins, w, cx))
                .child(label),
        );
    }

    let on_toggle = actions.on_toggle_enabled;
    let on_save = actions.on_save_pin;
    let on_lock_now = actions.on_lock_now;
    let on_clear = actions.on_clear_pin;
    let on_close = actions.on_close;

    div()
        .id("applock-settings-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x00000088))
        .track_focus(&state.focus)
        .on_key_down(move |ev, w, cx| {
            cx.stop_propagation();
            (actions.on_key_down)(ev, w, cx);
        })
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w(px(390.0))
                .p(px(20.0))
                .rounded(px(12.0))
                .bg(theme.bg_chrome)
                .border_1()
                .border_color(theme.border_hairline)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child("🔒 App Lock Security"),
                        )
                        .child(
                            div()
                                .id("applock-settings-close")
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(5.0))
                                .text_size(px(13.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| on_close(w, cx))
                                .child("×"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child("Protect the local app with a salted PIN (PBKDF2-HMAC-SHA256) and automatic idle timeout."),
                )
                .when(has_pin, |el| {
                    el.child(
                        div()
                            .id("applock-enable-toggle")
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.border_hairline)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(move |_, w, cx| on_toggle(next_enabled, w, cx))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_primary)
                                    .child("Require PIN on Launch & Idle"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if cfg.enabled {
                                        theme.accent_primary
                                    } else {
                                        theme.text_muted
                                    })
                                    .child(if cfg.enabled { "ON" } else { "OFF" }),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child("Idle Auto-Lock Timeout"),
                        )
                        .child(idle_row),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child(if has_pin { "Change PIN" } else { "Set App Lock PIN" }),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(8.0))
                                .rounded(px(7.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.accent_primary)
                                .text_size(px(12.5))
                                .text_color(if state.pin_input.is_empty() {
                                    theme.text_muted
                                } else {
                                    theme.text_primary
                                })
                                .child(masked),
                        ),
                )
                .when_some(state.error.clone(), |el, err| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0xef4444))
                            .child(err),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .when(has_pin, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("applock-lock-now-btn")
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .bg(theme.bg_canvas)
                                            .border_1()
                                            .border_color(theme.border_hairline)
                                            .text_size(px(11.5))
                                            .text_color(theme.accent_primary)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .on_click(move |_, w, cx| on_lock_now(w, cx))
                                            .child("Lock Now"),
                                    )
                                    .child(
                                        div()
                                            .id("applock-clear-pin-btn")
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(6.0))
                                            .bg(theme.bg_canvas)
                                            .border_1()
                                            .border_color(theme.border_hairline)
                                            .text_size(px(11.5))
                                            .text_color(rgb(0xef4444))
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .on_click(move |_, w, cx| on_clear(w, cx))
                                            .child("Remove PIN"),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .id("applock-save-pin-btn")
                                .ml_auto()
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(theme.accent_primary)
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(0xffffff))
                                .cursor_pointer()
                                .on_click(move |_, w, cx| on_save(w, cx))
                                .child("Save PIN"),
                        ),
                ),
        )
        .into_any_element()
}

pub struct NoteLockModalActions {
    pub on_select_field: NoteLockFieldCb,
    pub on_confirm: SecurityActionCb,
    pub on_cancel: SecurityActionCb,
    pub on_key_down: SecurityKeyCb,
}

pub fn render_note_lock_modal(
    state: &NoteLockModalState,
    theme: &Theme,
    actions: NoteLockModalActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let f1 = actions.on_select_field.clone();
    let f2 = actions.on_select_field;
    let pass_masked = if state.passphrase.is_empty() {
        "Enter passphrase (4+ chars)".to_owned()
    } else {
        "•".repeat(state.passphrase.chars().count())
    };
    let conf_masked = if state.confirm.is_empty() {
        "Confirm passphrase".to_owned()
    } else {
        "•".repeat(state.confirm.chars().count())
    };

    div()
        .id("note-lock-modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x00000088))
        .track_focus(&state.focus)
        .on_key_down(move |ev, w, cx| {
            cx.stop_propagation();
            (actions.on_key_down)(ev, w, cx);
        })
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w(px(380.0))
                .p(px(20.0))
                .rounded(px(12.0))
                .bg(theme.bg_chrome)
                .border_1()
                .border_color(theme.border_hairline)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("🔒 Encrypt & Lock Note"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child("Encrypts this note's body with XChaCha20-Poly1305 before saving to disk and syncing to GitHub. Keep your passphrase safe — there is no recovery key."),
                )
                .child(
                    div()
                        .id("note-lock-pass-field")
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(7.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(if state.active_field == NoteLockField::Passphrase {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .text_size(px(12.5))
                        .text_color(if state.passphrase.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .cursor_text()
                        .on_click(move |_, w, cx| f1(NoteLockField::Passphrase, w, cx))
                        .child(pass_masked),
                )
                .child(
                    div()
                        .id("note-lock-confirm-field")
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(7.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(if state.active_field == NoteLockField::Confirm {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .text_size(px(12.5))
                        .text_color(if state.confirm.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .cursor_text()
                        .on_click(move |_, w, cx| f2(NoteLockField::Confirm, w, cx))
                        .child(conf_masked),
                )
                .when_some(state.error.clone(), |el, err| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0xef4444))
                            .child(err),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("note-lock-cancel")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_size(px(12.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| (actions.on_cancel)(w, cx))
                                .child("Cancel"),
                        )
                        .child(
                            div()
                                .id("note-lock-submit")
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .bg(theme.accent_primary)
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(0xffffff))
                                .cursor_pointer()
                                .on_click(move |_, w, cx| (actions.on_confirm)(w, cx))
                                .child("Encrypt Note"),
                        ),
                ),
        )
        .into_any_element()
}

pub struct LockedNoteUnlockActions {
    pub on_unlock_temp: SecurityActionCb,
    pub on_decrypt_perm: SecurityActionCb,
    pub on_focus_input: SecurityActionCb,
    pub on_key_down: SecurityKeyCb,
}

pub fn render_locked_note_card(
    title: &str,
    state: &LockedNoteUnlockState,
    theme: &Theme,
    actions: LockedNoteUnlockActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let masked = if state.passphrase.is_empty() {
        "Click here & type passphrase...".to_owned()
    } else {
        "•".repeat(state.passphrase.chars().count())
    };

    div()
        .id("locked-note-card-pane")
        .flex_1()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.bg_canvas)
        .track_focus(&state.focus)
        .on_key_down(move |ev, w, cx| (actions.on_key_down)(ev, w, cx))
        .child(
            div()
                .w(px(380.0))
                .p(px(24.0))
                .rounded(px(14.0))
                .bg(theme.bg_chrome)
                .border_1()
                .border_color(theme.border_hairline)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .child(div().text_size(px(28.0)).child("🔐"))
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.text_secondary)
                        .text_center()
                        .child("This note is encrypted with XChaCha20-Poly1305. Unlock temporarily for this session or decrypt it permanently."),
                )
                .child(
                    div()
                        .id("locked-note-pass-input")
                        .w_full()
                        .px(px(12.0))
                        .py(px(9.0))
                        .rounded(px(8.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.accent_primary)
                        .text_size(px(12.5))
                        .text_color(if state.passphrase.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .cursor_text()
                        .on_click(move |_, w, cx| (actions.on_focus_input)(w, cx))
                        .child(masked),
                )
                .when_some(state.error.clone(), |el, err| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(0xef4444))
                            .child(err),
                    )
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("locked-note-unlock-temp")
                                .flex_1()
                                .py(px(8.0))
                                .rounded(px(7.0))
                                .bg(theme.accent_primary)
                                .text_center()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(0xffffff))
                                .cursor_pointer()
                                .on_click(move |_, w, cx| (actions.on_unlock_temp)(w, cx))
                                .child("View Temporarily"),
                        )
                        .child(
                            div()
                                .id("locked-note-decrypt-perm")
                                .flex_1()
                                .py(px(8.0))
                                .rounded(px(7.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_center()
                                .text_size(px(12.0))
                                .text_color(theme.text_primary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| (actions.on_decrypt_perm)(w, cx))
                                .child("Decrypt Note"),
                        ),
                ),
        )
        .into_any_element()
}
