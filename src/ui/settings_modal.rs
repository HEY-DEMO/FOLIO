use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};

use crate::app::sync::SyncStatus;
use crate::app::theme::{Theme, parse_hex_hsla};
use crate::app::updater::{CURRENT_VERSION, UpdateStatus};
use crate::storage::config_store::StoredConfig;

use super::format_toolbar::{FONT_SIZES, TEXT_COLOR_SWATCHES};
use super::icons::{FolioIcon, lucide_icon};
use super::security_modals::{
    AppLockSettingsActions, AppLockSettingsModalState, render_app_lock_settings_body,
};
use super::sync_modal::{SyncModalActions, SyncModalState, render_sync_settings_body};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCategory {
    Appearance,
    JournalReminders,
    Security,
    SyncBackup,
    UpdatesStartup,
}

impl SettingsCategory {
    pub const ALL: &'static [Self] = &[
        Self::Appearance,
        Self::JournalReminders,
        Self::Security,
        Self::SyncBackup,
        Self::UpdatesStartup,
    ];
}

pub const fn settings_category_label(cat: SettingsCategory) -> &'static str {
    match cat {
        SettingsCategory::Appearance => "Appearance",
        SettingsCategory::JournalReminders => "Journal & Reminders",
        SettingsCategory::Security => "Security",
        SettingsCategory::SyncBackup => "Sync & Backup",
        SettingsCategory::UpdatesStartup => "Updates & Startup",
    }
}

pub const fn settings_category_icon(cat: SettingsCategory) -> FolioIcon {
    match cat {
        SettingsCategory::Appearance => FolioIcon::Palette,
        SettingsCategory::JournalReminders => FolioIcon::CalendarDays,
        SettingsCategory::Security => FolioIcon::Lock,
        SettingsCategory::SyncBackup => FolioIcon::CloudCheck,
        SettingsCategory::UpdatesStartup => FolioIcon::RefreshCw,
    }
}

pub fn format_reminder_time(hour: u8, minute: u8) -> String {
    format!("{:02}:{:02}", hour % 24, minute % 60)
}

#[derive(Clone, Debug)]
pub struct SettingsModalState {
    pub focus: FocusHandle,
    pub active_category: SettingsCategory,
    pub sync: SyncModalState,
    pub app_lock: AppLockSettingsModalState,
}

impl SettingsModalState {
    pub fn new(category: SettingsCategory, cfg: &StoredConfig, cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            active_category: category,
            sync: SyncModalState::from_config(&cfg.sync, cx),
            app_lock: AppLockSettingsModalState::new(&cfg.app_lock, cx),
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        match self.active_category {
            SettingsCategory::SyncBackup => self.sync.handle_key_down(event),
            SettingsCategory::Security => self.app_lock.handle_key_down(event),
            SettingsCategory::Appearance
            | SettingsCategory::JournalReminders
            | SettingsCategory::UpdatesStartup => false,
        }
    }
}

pub type SettingsSimpleCb = Box<dyn Fn(&mut Window, &mut App)>;
pub type SettingsCatCb = Rc<dyn Fn(SettingsCategory, &mut Window, &mut App)>;
pub type SettingsStringCb = Arc<dyn Fn(String, &mut Window, &mut App)>;
pub type SettingsSizeCb = Arc<dyn Fn(f32, &mut Window, &mut App)>;
pub type SettingsOptStringCb = Arc<dyn Fn(Option<String>, &mut Window, &mut App)>;
pub type SettingsUsizeCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type SettingsIsizeCb = Rc<dyn Fn(isize, &mut Window, &mut App)>;
pub type SettingsU8Cb = Rc<dyn Fn(u8, &mut Window, &mut App)>;
pub type SettingsKeyCb = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct SettingsModalActions {
    pub on_close: SettingsSimpleCb,
    pub on_select_category: SettingsCatCb,
    pub on_toggle_theme: SettingsSimpleCb,
    pub on_set_default_font: SettingsStringCb,
    pub on_set_default_size: SettingsSizeCb,
    pub on_set_default_text_color: SettingsOptStringCb,
    pub on_set_default_accent_color: SettingsOptStringCb,
    pub on_set_tab_size: SettingsUsizeCb,
    pub on_toggle_daily_reminder: SettingsSimpleCb,
    pub on_step_reminder_hour: SettingsIsizeCb,
    pub on_set_reminder_minute: SettingsU8Cb,
    pub on_export_workspace_zip: SettingsSimpleCb,
    pub on_empty_trash: SettingsSimpleCb,
    pub on_check_for_updates: SettingsSimpleCb,
    pub on_toggle_check_updates_on_startup: SettingsSimpleCb,
    pub on_toggle_launch_on_startup: SettingsSimpleCb,
    pub app_lock: AppLockSettingsActions,
    pub sync: SyncModalActions,
    pub on_key_down: SettingsKeyCb,
}

const ACCENT_PRESETS: &[(&str, Option<&str>)] = &[
    ("Default", None),
    ("Copper", Some("#d97706")),
    ("Sky", Some("#38bdf8")),
    ("Blue", Some("#60a5fa")),
    ("Violet", Some("#a855f7")),
    ("Emerald", Some("#10b981")),
    ("Rose", Some("#f43f5e")),
    ("Teal", Some("#14b8a6")),
];

fn setting_pill(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    selected: bool,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = theme.bg_tab_hover;
    div()
        .id(id)
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .bg(if selected {
            theme.accent_soft
        } else {
            theme.bg_canvas
        })
        .border_1()
        .border_color(if selected {
            theme.accent_primary
        } else {
            theme.border_hairline
        })
        .text_size(px(11.5))
        .font_weight(if selected {
            gpui::FontWeight::SEMIBOLD
        } else {
            gpui::FontWeight::NORMAL
        })
        .text_color(if selected {
            theme.accent_primary
        } else {
            theme.text_secondary
        })
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, w, cx| on_click(w, cx))
        .child(label.into())
}

fn section_label(title: &str, theme: &Theme) -> impl IntoElement {
    div()
        .text_size(px(11.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text_secondary)
        .child(title.to_owned())
}

#[allow(clippy::too_many_arguments)]
pub fn render_settings_modal(
    state: &SettingsModalState,
    cfg: &StoredConfig,
    fonts: &[String],
    sync_status: &SyncStatus,
    trash_count: usize,
    update_status: &UpdateStatus,
    theme: &Theme,
    actions: SettingsModalActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;

    let mut rail = div()
        .w(px(196.0))
        .h_full()
        .flex_shrink_0()
        .p(px(10.0))
        .border_r_1()
        .border_color(theme.border_hairline)
        .bg(theme.bg_canvas)
        .flex()
        .flex_col()
        .gap(px(4.0));

    for &cat in SettingsCategory::ALL {
        let active = state.active_category == cat;
        let on_cat = actions.on_select_category.clone();
        rail = rail.child(
            div()
                .id(("settings-cat", cat as usize))
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(if active {
                    theme.accent_soft
                } else {
                    gpui::hsla(0.0, 0.0, 0.0, 0.0)
                })
                .border_1()
                .border_color(if active {
                    theme.accent_primary
                } else {
                    gpui::hsla(0.0, 0.0, 0.0, 0.0)
                })
                .text_size(px(12.5))
                .font_weight(if active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(if active {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                })
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| on_cat(cat, w, cx))
                .child(lucide_icon(
                    settings_category_icon(cat),
                    14.5,
                    if active {
                        theme.accent_primary
                    } else {
                        theme.text_secondary
                    },
                ))
                .child(settings_category_label(cat)),
        );
    }

    let content_body: AnyElement = match state.active_category {
        SettingsCategory::Appearance => {
            let on_theme_dark = actions.on_toggle_theme;
            let on_font = actions.on_set_default_font;
            let on_size = actions.on_set_default_size;
            let on_text_c = actions.on_set_default_text_color;
            let on_acc_c = actions.on_set_default_accent_color;
            let on_tab = actions.on_set_tab_size;

            let font_list = div()
                .id("settings-font-scroll")
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .max_h(px(110.0))
                .overflow_y_scroll()
                .children(fonts.iter().take(24).enumerate().map(|(i, f)| {
                    let selected = f.eq_ignore_ascii_case(&cfg.editor_font_family);
                    let f_val = f.clone();
                    let cb = on_font.clone();
                    setting_pill(("settings-font-opt", i), f.clone(), selected, theme, move |w, cx| {
                        cb(f_val.clone(), w, cx);
                    })
                }));

            let size_row = div()
                .flex()
                .flex_wrap()
                .gap(px(5.0))
                .children(FONT_SIZES.iter().enumerate().map(|(i, &sz)| {
                    let selected = (cfg.editor_font_size - sz).abs() < 0.5;
                    let cb = on_size.clone();
                    setting_pill(
                        ("settings-size-opt", i),
                        format!("{} px", sz as u32),
                        selected,
                        theme,
                        move |w, cx| cb(sz, w, cx),
                    )
                }));

            let text_swatches = div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .children(TEXT_COLOR_SWATCHES.iter().enumerate().map(|(i, &(lbl, hex))| {
                    let selected = cfg.editor_text_color.as_deref() == hex;
                    let cb = on_text_c.clone();
                    let owned = hex.map(ToOwned::to_owned);
                    let swatch_bg = hex.and_then(parse_hex_hsla).unwrap_or(theme.text_primary);
                    div()
                        .id(("settings-tc", i))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(if selected { theme.accent_soft } else { theme.bg_canvas })
                        .border_1()
                        .border_color(if selected {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| cb(owned.clone(), w, cx))
                        .child(
                            div()
                                .size(px(11.0))
                                .rounded(px(3.0))
                                .bg(swatch_bg)
                                .border_1()
                                .border_color(theme.border_hairline),
                        )
                        .child(lbl)
                }));

            let accent_swatches = div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .children(ACCENT_PRESETS.iter().enumerate().map(|(i, &(lbl, hex))| {
                    let selected = cfg.editor_accent_color.as_deref() == hex;
                    let cb = on_acc_c.clone();
                    let owned = hex.map(ToOwned::to_owned);
                    let swatch_bg = hex.and_then(parse_hex_hsla).unwrap_or(theme.accent_primary);
                    div()
                        .id(("settings-acc", i))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(if selected { theme.accent_soft } else { theme.bg_canvas })
                        .border_1()
                        .border_color(if selected {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| cb(owned.clone(), w, cx))
                        .child(div().size(px(11.0)).rounded_full().bg(swatch_bg))
                        .child(lbl)
                }));

            let tab_on_2 = on_tab.clone();
            let tab_on_4 = on_tab;
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section_label("Theme Mode", theme))
                        .child(
                            div()
                                .id("settings-theme-toggle")
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_size(px(11.5))
                                .text_color(theme.text_primary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| on_theme_dark(w, cx))
                                .child(lucide_icon(
                                    if cfg.dark_mode { FolioIcon::Sun } else { FolioIcon::Moon },
                                    13.0,
                                    theme.accent_primary,
                                ))
                                .child(if cfg.dark_mode { "Obsidian Slate (Dark)" } else { "Warm Paper (Light)" }),
                        ),
                )
                .child(div().flex().flex_col().gap(px(6.0)).child(section_label("Accent Color", theme)).child(accent_swatches))
                .child(div().flex().flex_col().gap(px(6.0)).child(section_label("Default Font Family", theme)).child(font_list))
                .child(div().flex().flex_col().gap(px(6.0)).child(section_label("Default Font Size", theme)).child(size_row))
                .child(div().flex().flex_col().gap(px(6.0)).child(section_label("Default Text Color", theme)).child(text_swatches))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section_label("Editor Tab Width", theme))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(setting_pill("settings-tab-2", "2 spaces", cfg.tab_size == 2, theme, move |w, cx| tab_on_2(2, w, cx)))
                                .child(setting_pill("settings-tab-4", "4 spaces", cfg.tab_size != 2, theme, move |w, cx| tab_on_4(4, w, cx))),
                        ),
                )
                .into_any_element()
        }
        SettingsCategory::JournalReminders => {
            let daily = cfg.daily_reminder;
            let on_toggle = actions.on_toggle_daily_reminder;
            let on_dec = actions.on_step_reminder_hour.clone();
            let on_inc = actions.on_step_reminder_hour;
            let on_min = actions.on_set_reminder_minute;

            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Daily Journal Reminders"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child("Show an in-app daily prompt when today's journal hasn't been started after your chosen reminder time."),
                )
                .child(
                    div()
                        .id("settings-daily-rem-toggle")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_hairline)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_toggle(w, cx))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.text_primary)
                                .child("Enable Daily Journal Habit Reminder"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if daily.enabled {
                                    theme.accent_primary
                                } else {
                                    theme.text_muted
                                })
                                .child(if daily.enabled { "ON" } else { "OFF" }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section_label("Reminder Hour", theme))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(setting_pill("settings-rem-h-dec", "−", false, theme, move |w, cx| on_dec(-1, w, cx)))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .text_center()
                                        .text_size(px(13.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.text_primary)
                                        .child(format_reminder_time(daily.hour, daily.minute)),
                                )
                                .child(setting_pill("settings-rem-h-inc", "+", false, theme, move |w, cx| on_inc(1, w, cx))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(section_label("Minute", theme))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .children([0u8, 15, 30, 45].into_iter().map(|m| {
                                    let cb = on_min.clone();
                                    setting_pill(
                                        ("settings-rem-min", m as usize),
                                        format!(":{m:02}"),
                                        daily.minute == m,
                                        theme,
                                        move |w, cx| cb(m, w, cx),
                                    )
                                })),
                        ),
                )
                .into_any_element()
        }
        SettingsCategory::Security => render_app_lock_settings_body(
            &state.app_lock,
            &cfg.app_lock,
            theme,
            actions.app_lock,
        )
        .into_any_element(),
        SettingsCategory::SyncBackup => {
            let sync_body = render_sync_settings_body(
                &state.sync,
                &cfg.sync,
                sync_status,
                theme,
                actions.sync,
            );
            let on_zip = actions.on_export_workspace_zip;
            let on_empty = actions.on_empty_trash;

            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(sync_body)
                .child(div().h(px(1.0)).w_full().bg(theme.border_hairline))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(section_label("Workspace Backup & Trash", theme))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id("settings-export-zip-btn")
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .px(px(12.0))
                                        .py(px(7.0))
                                        .rounded(px(7.0))
                                        .bg(theme.bg_canvas)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(12.0))
                                        .text_color(theme.text_primary)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover))
                                        .on_click(move |_, w, cx| on_zip(w, cx))
                                        .child(lucide_icon(FolioIcon::Download, 13.0, theme.accent_primary))
                                        .child("Export Full Workspace (.zip)"),
                                )
                                .child(
                                    div()
                                        .id("settings-empty-trash-btn")
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .px(px(12.0))
                                        .py(px(7.0))
                                        .rounded(px(7.0))
                                        .bg(theme.bg_canvas)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(12.0))
                                        .text_color(if trash_count > 0 {
                                            theme.status_error
                                        } else {
                                            theme.text_muted
                                        })
                                        .when(trash_count > 0, |el| {
                                            el.cursor_pointer()
                                                .hover(move |s| s.bg(hover))
                                                .on_click(move |_, w, cx| on_empty(w, cx))
                                        })
                                        .child(lucide_icon(
                                            FolioIcon::Trash2,
                                            13.0,
                                            if trash_count > 0 {
                                                theme.status_error
                                            } else {
                                                theme.text_muted
                                            },
                                        ))
                                        .child(format!("Empty Trash ({trash_count})")),
                                ),
                        ),
                )
                .into_any_element()
        }
        SettingsCategory::UpdatesStartup => {
            let on_check = actions.on_check_for_updates;
            let on_toggle_auto = actions.on_toggle_check_updates_on_startup;
            let on_toggle_launch = actions.on_toggle_launch_on_startup;
            let busy = update_status.is_busy();
            let status_color = if matches!(update_status, UpdateStatus::Error(_)) {
                theme.status_error
            } else {
                theme.text_secondary
            };

            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Application Updates"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child(format!("Current version: FOLIO v{CURRENT_VERSION}")),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(status_color)
                        .child(update_status.text()),
                )
                .child(
                    div()
                        .id("settings-check-updates-btn")
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(7.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_hairline)
                        .text_size(px(12.0))
                        .text_color(if busy { theme.text_muted } else { theme.text_primary })
                        .when(!busy, |el| {
                            el.cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| on_check(w, cx))
                        })
                        .child(lucide_icon(FolioIcon::RefreshCw, 13.0, theme.accent_primary))
                        .child(if busy { "Working..." } else { "Check for Updates" }),
                )
                .child(
                    div()
                        .id("settings-auto-update-toggle")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_hairline)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_toggle_auto(w, cx))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.text_primary)
                                .child("Check for updates on startup"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if cfg.check_updates_on_startup {
                                    theme.accent_primary
                                } else {
                                    theme.text_muted
                                })
                                .child(if cfg.check_updates_on_startup { "ON" } else { "OFF" }),
                        ),
                )
                .child(div().h(px(1.0)).w_full().bg(theme.border_hairline))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Windows Startup"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child("Start FOLIO automatically when you sign in to Windows."),
                )
                .child(
                    div()
                        .id("settings-launch-startup-toggle")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_hairline)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_toggle_launch(w, cx))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.text_primary)
                                .child("Launch FOLIO on Windows startup"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if cfg.launch_on_startup {
                                    theme.accent_primary
                                } else {
                                    theme.text_muted
                                })
                                .child(if cfg.launch_on_startup { "ON" } else { "OFF" }),
                        ),
                )
                .into_any_element()
        }
    };

    let on_close = actions.on_close;
    let card = div()
        .id("settings-modal-card")
        .track_focus(&state.focus)
        .w(px(680.0))
        .h(px(520.0))
        .rounded(px(12.0))
        .bg(theme.bg_chrome)
        .border_1()
        .border_color(theme.border_hairline)
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        .on_key_down(move |ev, w, cx| (actions.on_key_down)(ev, w, cx))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(16.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(theme.border_hairline)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(lucide_icon(FolioIcon::Settings, 16.0, theme.accent_primary))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child("Settings"),
                        ),
                )
                .child(
                    div()
                        .id("settings-modal-close")
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .text_size(px(14.0))
                        .text_color(theme.text_secondary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_close(w, cx))
                        .child(lucide_icon(FolioIcon::X, 15.0, theme.text_secondary)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(rail)
                .child(
                    div()
                        .id("settings-modal-content")
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .p(px(18.0))
                        .child(content_body),
                ),
        );

    div()
        .id("settings-modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.bg_modal_backdrop)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(card)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_modal_exposes_five_categories_and_routes_fields() {
        assert_eq!(
            SettingsCategory::ALL,
            &[
                SettingsCategory::Appearance,
                SettingsCategory::JournalReminders,
                SettingsCategory::Security,
                SettingsCategory::SyncBackup,
                SettingsCategory::UpdatesStartup,
            ]
        );
        assert_eq!(
            settings_category_label(SettingsCategory::Appearance),
            "Appearance"
        );
        assert_eq!(
            settings_category_label(SettingsCategory::JournalReminders),
            "Journal & Reminders"
        );
        assert_eq!(
            settings_category_label(SettingsCategory::Security),
            "Security"
        );
        assert_eq!(
            settings_category_label(SettingsCategory::SyncBackup),
            "Sync & Backup"
        );
        assert_eq!(
            settings_category_icon(SettingsCategory::Appearance),
            FolioIcon::Palette
        );
        assert_eq!(
            settings_category_icon(SettingsCategory::JournalReminders),
            FolioIcon::CalendarDays
        );
        assert_eq!(
            settings_category_icon(SettingsCategory::Security),
            FolioIcon::Lock
        );
        assert_eq!(
            settings_category_icon(SettingsCategory::SyncBackup),
            FolioIcon::CloudCheck
        );
        assert_eq!(
            settings_category_label(SettingsCategory::UpdatesStartup),
            "Updates & Startup"
        );
        assert_eq!(
            settings_category_icon(SettingsCategory::UpdatesStartup),
            FolioIcon::RefreshCw
        );
        assert_eq!(format_reminder_time(21, 5), "21:05");
        assert_eq!(format_reminder_time(25, 75), "01:15");
    }
}
