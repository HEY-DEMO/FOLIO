use std::ops::Range;
use std::sync::Arc;

use gpui::{
    AnimationExt, AnyElement, App, Context, CursorStyle, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Render, SharedString, SpringAnimation,
    StatefulInteractiveElement, Styled, UTF16Selection, Window, canvas, deferred, div, px, rgba,
};

use crate::app::actions::{Backspace, Delete, SelectAll};
use crate::app::config::Config;
use crate::app::keymap::EDITOR_KEY_CONTEXT;
use crate::app::theme::{Theme, parse_hex_hsla};
use crate::core::markdown::{InlineStyle, InlineStylePatch};

use super::icons::{FolioIcon, lucide_icon};
use super::primitives::FolioSprings;

pub const FORMAT_TOOLBAR_HEIGHT: f32 = 38.0;
pub const TOOLBAR_MENU_COUNT: usize = 4;

pub fn toolbar_menu_icon(menu: ToolbarMenu) -> FolioIcon {
    match menu {
        ToolbarMenu::Font => FolioIcon::Type,
        ToolbarMenu::Size => FolioIcon::ALargeSmall,
        ToolbarMenu::TextColor => FolioIcon::Palette,
        ToolbarMenu::Highlight => FolioIcon::Highlighter,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarMenu {
    Font,
    Size,
    TextColor,
    Highlight,
}

/// Small single-line text field used by toolbar popups (font search and hex color inputs).
pub struct ToolbarTextField {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    marked_range: Option<Range<usize>>,
}

impl ToolbarTextField {
    pub fn new(placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::from(""),
            placeholder: placeholder.to_owned().into(),
            selected_range: 0..0,
            marked_range: None,
        }
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    fn cursor_offset(&self) -> usize {
        self.selected_range.end
    }

    fn previous_boundary(&self, byte: usize) -> usize {
        self.content[..byte.min(self.content.len())]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    fn next_boundary(&self, byte: usize) -> usize {
        let mut chars = self.content[byte.min(self.content.len())..].char_indices();
        chars.next();
        chars
            .next()
            .map(|(i, _)| byte + i)
            .unwrap_or(self.content.len())
    }

    fn byte_to_utf16(&self, byte: usize) -> usize {
        self.content[..byte.min(self.content.len())]
            .encode_utf16()
            .count()
    }

    fn utf16_to_byte(&self, utf16: usize) -> usize {
        let mut count = 0usize;
        for (byte_idx, ch) in self.content.char_indices() {
            if count >= utf16 {
                return byte_idx;
            }
            count += ch.len_utf16();
        }
        self.content.len()
    }

    fn on_mouse_down(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        window.request_virtual_keyboard();
        let end = self.content.len();
        self.selected_range = end..end;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn on_backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let cursor = self.cursor_offset();
            let prev = self.previous_boundary(cursor);
            if prev == cursor {
                return;
            }
            self.selected_range = prev..cursor;
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let cursor = self.cursor_offset();
            let next = self.next_boundary(cursor);
            if next == cursor {
                return;
            }
            self.selected_range = cursor..next;
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.content.len();
        self.selected_range = 0..len;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }
}

impl Focusable for ToolbarTextField {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ToolbarTextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let focused = self.focus_handle.is_focused(window);
        let is_empty = self.content.is_empty();
        let display: SharedString = if is_empty {
            self.placeholder.clone()
        } else {
            self.content.clone()
        };
        let focus_handle = self.focus_handle.clone();
        let input_entity = cx.entity();

        div()
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(24.0))
            .px(px(6.0))
            .rounded(px(5.0))
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(if focused {
                theme.accent_primary
            } else {
                theme.border_hairline
            })
            .key_context(EDITOR_KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_action(cx.listener(Self::on_backspace))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_select_all))
            .cursor(CursorStyle::IBeam)
            .text_size(px(11.5))
            .text_color(if is_empty {
                theme.text_muted
            } else {
                theme.text_primary
            })
            .child(display)
            .child(
                canvas(
                    move |_bounds, _window, _cx| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &focus_handle,
                            ElementInputHandler::new(bounds, input_entity.clone()),
                            cx,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

impl EntityInputHandler for ToolbarTextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.utf16_to_byte(range_utf16.start);
        let end = self.utf16_to_byte(range_utf16.end);
        actual_range.replace(self.byte_to_utf16(start)..self.byte_to_utf16(end));
        Some(self.content[start..end].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.byte_to_utf16(self.selected_range.start)
                ..self.byte_to_utf16(self.selected_range.end),
            reversed: false,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = self.utf16_to_byte(range_utf16.start);
        let end = self.utf16_to_byte(range_utf16.end);
        self.selected_range = start..end;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|r| self.byte_to_utf16(r.start)..self.byte_to_utf16(r.end))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|r| self.utf16_to_byte(r.start)..self.utf16_to_byte(r.end))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        let start = range.start.min(self.content.len());
        let end = range.end.min(self.content.len());
        let updated = format!(
            "{}{}{}",
            &self.content[..start],
            new_text,
            &self.content[end..]
        );
        self.content = updated.into();
        self.selected_range = start + new_text.len()..start + new_text.len();
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|r| self.utf16_to_byte(r.start)..self.utf16_to_byte(r.end))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        let start = range.start.min(self.content.len());
        let end = range.end.min(self.content.len());
        let updated = format!(
            "{}{}{}",
            &self.content[..start],
            new_text,
            &self.content[end..]
        );
        self.content = updated.into();
        self.selected_range = start + new_text.len()..start + new_text.len();
        self.marked_range = (!new_text.is_empty()).then_some(start..start + new_text.len());
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        _bounds: gpui::Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<Pixels>> {
        None
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

pub struct FormatToolbarState {
    pub active_menu: Option<ToolbarMenu>,
    pub cached_fonts: Vec<String>,
    pub font_search: Entity<ToolbarTextField>,
    pub custom_text_hex: Entity<ToolbarTextField>,
    pub custom_highlight_hex: Entity<ToolbarTextField>,
}

impl FormatToolbarState {
    pub fn fonts_list(&mut self, window: &Window) -> Vec<String> {
        if self.cached_fonts.is_empty() {
            let mut list = vec![
                "Cascadia Mono".to_owned(),
                "Consolas".to_owned(),
                "Segoe UI".to_owned(),
                "Georgia".to_owned(),
                "Times New Roman".to_owned(),
                "Menlo".to_owned(),
                "Arial".to_owned(),
            ];
            for name in window.text_system().all_font_names() {
                if !name.starts_with('.') && !list.iter().any(|existing| existing == &name) {
                    list.push(name);
                }
                if list.len() >= 60 {
                    break;
                }
            }
            self.cached_fonts = list;
        }
        self.cached_fonts.clone()
    }
}

pub const FONT_SIZES: &[f32] = &[
    10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0,
];

pub const TEXT_COLOR_SWATCHES: &[(&str, Option<&str>)] = &[
    ("Default", None),
    ("Ink", Some("#18181b")),
    ("Slate", Some("#475569")),
    ("Light", Some("#e4e4e7")),
    ("Blue", Some("#60a5fa")),
    ("Sky", Some("#38bdf8")),
    ("Teal", Some("#2dd4bf")),
    ("Emerald", Some("#34d399")),
    ("Lime", Some("#a3e635")),
    ("Amber", Some("#fbbf24")),
    ("Orange", Some("#fb923c")),
    ("Coral", Some("#f87171")),
    ("Rose", Some("#fb7185")),
    ("Pink", Some("#f472b6")),
    ("Violet", Some("#c084fc")),
    ("Indigo", Some("#818cf8")),
];

pub const HIGHLIGHT_SWATCHES: &[(&str, Option<&str>)] = &[
    ("None", None),
    ("Yellow", Some("#fef08a")),
    ("Mint", Some("#bbf7d0")),
    ("Sky", Some("#bae6fd")),
    ("Lavender", Some("#e9d5ff")),
    ("Rose", Some("#fecdd3")),
    ("Peach", Some("#fed7aa")),
    ("Lime", Some("#d9f99d")),
    ("Teal", Some("#99f6e4")),
    ("Fuchsia", Some("#f5d0fe")),
    ("Sand", Some("#fde68a")),
    ("Ice", Some("#e0f2fe")),
];

pub type ToolbarMenuCallback = Arc<dyn Fn(ToolbarMenu, &mut Window, &mut App)>;
pub type ApplyStyleCallback = Arc<dyn Fn(InlineStylePatch, &mut Window, &mut App)>;
pub type ToolbarActionCallback = Box<dyn Fn(&mut Window, &mut App)>;

pub struct FormatToolbarActions {
    pub on_toggle_menu: ToolbarMenuCallback,
    pub on_apply_style: ApplyStyleCallback,
    pub on_clear_style: ToolbarActionCallback,
    pub on_insert_image: ToolbarActionCallback,
    pub on_toggle_raw_mode: ToolbarActionCallback,
}

fn chip_button(
    id: &'static str,
    label: String,
    active: bool,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    icon_chip_button(id, None, Some(label), active, theme, on_click)
}

fn icon_chip_button(
    id: &'static str,
    icon: Option<FolioIcon>,
    label: Option<String>,
    active: bool,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = theme.bg_tab_hover;
    let fg = if active {
        theme.accent_primary
    } else {
        theme.text_primary
    };
    let mut el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .h(px(26.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .bg(if active {
            theme.accent_soft
        } else {
            theme.bg_card
        })
        .border_1()
        .border_color(if active {
            theme.accent_primary
        } else {
            theme.border_hairline
        })
        .text_size(px(11.5))
        .text_color(fg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, w, cx| on_click(w, cx));
    if let Some(icon_kind) = icon {
        el = el.child(lucide_icon(icon_kind, 13.0, fg));
    }
    if let Some(text) = label {
        el = el.child(text);
    }
    el
}

fn segment_group(theme: &Theme) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(3.0))
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_hairline)
}

fn popup_shell(
    id: &'static str,
    top: f32,
    left: Option<f32>,
    right: Option<f32>,
    width: f32,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let mut el = div()
        .id(id)
        .absolute()
        .top(px(top))
        .w(px(width))
        .p(px(8.0))
        .rounded(px(10.0))
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.border_subtle)
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation());
    if let Some(l) = left {
        el = el.left(px(l));
    }
    if let Some(r) = right {
        el = el.right(px(r));
    }
    el
}

pub struct FormatToolbarProps<'a> {
    pub raw_mode: bool,
    pub active_style: &'a InlineStyle,
    pub config: &'a Config,
    pub theme: &'a Theme,
}

pub fn render_format_toolbar(
    state: &mut FormatToolbarState,
    props: FormatToolbarProps<'_>,
    window: &Window,
    cx: &App,
    actions: FormatToolbarActions,
) -> AnyElement {
    let FormatToolbarProps {
        raw_mode,
        active_style,
        config,
        theme,
    } = props;
    let hover = theme.bg_tab_hover;
    let font_query = state.font_search.read(cx).content().trim().to_ascii_lowercase();
    let all_fonts = state.fonts_list(window);
    let fonts: Vec<String> = all_fonts
        .iter()
        .filter(|f| font_query.is_empty() || f.to_ascii_lowercase().contains(&font_query))
        .cloned()
        .collect();
    let active_menu = state.active_menu;

    let toggle_font = actions.on_toggle_menu.clone();
    let toggle_size = actions.on_toggle_menu.clone();
    let toggle_color = actions.on_toggle_menu.clone();
    let toggle_hl = actions.on_toggle_menu;

    let font_label = format!(
        "Font: {}",
        active_style
            .font_family
            .as_deref()
            .unwrap_or(&config.editor_font_family)
    );
    let size_label = format!(
        "{}px",
        active_style
            .font_size
            .unwrap_or(config.editor_font_size)
            .round() as u32
    );

    let bold_apply = actions.on_apply_style.clone();
    let bold_patch = InlineStylePatch {
        bold: Some(!active_style.bold),
        ..Default::default()
    };
    let italic_apply = actions.on_apply_style.clone();
    let italic_patch = InlineStylePatch {
        italic: Some(!active_style.italic),
        ..Default::default()
    };
    let underline_apply = actions.on_apply_style.clone();
    let underline_patch = InlineStylePatch {
        underline: Some(!active_style.underline),
        ..Default::default()
    };

    let mut bar = div()
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .w_full()
        .h(px(FORMAT_TOOLBAR_HEIGHT))
        .px(px(12.0))
        .bg(theme.bg_chrome)
        .border_b_1()
        .border_color(theme.border_hairline)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    segment_group(theme)
                        .child(icon_chip_button(
                            "fmt-font-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::Font)),
                            Some(font_label),
                            active_menu == Some(ToolbarMenu::Font),
                            theme,
                            move |w, cx| toggle_font(ToolbarMenu::Font, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-size-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::Size)),
                            Some(size_label),
                            active_menu == Some(ToolbarMenu::Size),
                            theme,
                            move |w, cx| toggle_size(ToolbarMenu::Size, w, cx),
                        )),
                )
                .child(
                    segment_group(theme)
                        .child(icon_chip_button(
                            "fmt-bold-btn",
                            Some(FolioIcon::Bold),
                            None,
                            active_style.bold,
                            theme,
                            move |w, cx| bold_apply(bold_patch.clone(), w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-italic-btn",
                            Some(FolioIcon::Italic),
                            None,
                            active_style.italic,
                            theme,
                            move |w, cx| italic_apply(italic_patch.clone(), w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-underline-btn",
                            Some(FolioIcon::Underline),
                            None,
                            active_style.underline,
                            theme,
                            move |w, cx| underline_apply(underline_patch.clone(), w, cx),
                        )),
                )
                .child(
                    segment_group(theme)
                        .child(icon_chip_button(
                            "fmt-color-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::TextColor)),
                            Some("Color".to_owned()),
                            active_menu == Some(ToolbarMenu::TextColor),
                            theme,
                            move |w, cx| toggle_color(ToolbarMenu::TextColor, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-highlight-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::Highlight)),
                            Some("Highlight".to_owned()),
                            active_menu == Some(ToolbarMenu::Highlight),
                            theme,
                            move |w, cx| toggle_hl(ToolbarMenu::Highlight, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-clear-btn",
                            Some(FolioIcon::Eraser),
                            Some("Clear".to_owned()),
                            false,
                            theme,
                            move |w, cx| (actions.on_clear_style)(w, cx),
                        )),
                )
                .child(icon_chip_button(
                    "fmt-insert-image-btn",
                    Some(FolioIcon::ImagePlus),
                    Some("Memory".to_owned()),
                    false,
                    theme,
                    move |w, cx| (actions.on_insert_image)(w, cx),
                )),
        )
        .child(
            segment_group(theme).child(icon_chip_button(
                "fmt-raw-toggle-btn",
                Some(FolioIcon::Code2),
                Some(if raw_mode {
                    "Live View".to_owned()
                } else {
                    "Raw .md".to_owned()
                }),
                raw_mode,
                theme,
                move |w, cx| (actions.on_toggle_raw_mode)(w, cx),
            )),
        );

    if let Some(menu) = active_menu {
        let popup: AnyElement = match menu {
            ToolbarMenu::Font => {
                let apply = actions.on_apply_style.clone();
                let no_fonts = fonts.is_empty();
                let mut list = popup_shell("fmt-font-menu", 36.0, Some(12.0), None, 250.0, theme)
                    .max_h(px(300.0));
                list = list
                    .child(state.font_search.clone())
                    .child(
                        div()
                            .px(px(4.0))
                            .text_size(px(10.5))
                            .text_color(theme.text_muted)
                            .child("Apply Font to Selection / Typing"),
                    )
                    .child(
                        div()
                            .id("fmt-font-list")
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .max_h(px(210.0))
                            .overflow_y_scroll()
                            .children(fonts.into_iter().enumerate().map(|(i, font_name)| {
                                let cb = apply.clone();
                                let name_val = font_name.clone();
                                div()
                                    .id(("fmt-font-opt", i))
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(5.0))
                                    .text_size(px(12.0))
                                    .text_color(theme.text_primary)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .on_click(move |_, w, cx| {
                                        cb(
                                            InlineStylePatch {
                                                font_family: Some(Some(name_val.clone())),
                                                ..Default::default()
                                            },
                                            w,
                                            cx,
                                        );
                                    })
                                    .child(font_name)
                            })),
                    );
                if no_fonts {
                    list = list.child(
                        div()
                            .px(px(8.0))
                            .py(px(6.0))
                            .text_size(px(11.0))
                            .text_color(theme.text_muted)
                            .child("No matching fonts"),
                    );
                }
                list.into_any_element()
            }
            ToolbarMenu::Size => {
                let apply = actions.on_apply_style.clone();
                let mut list = popup_shell("fmt-size-menu", 36.0, Some(150.0), None, 150.0, theme);
                for (i, &sz) in FONT_SIZES.iter().enumerate() {
                    let cb = apply.clone();
                    list = list.child(
                        div()
                            .id(("fmt-size-opt", i))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .text_size(px(12.0))
                            .text_color(theme.text_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(move |_, w, cx| {
                                cb(
                                    InlineStylePatch {
                                        font_size: Some(Some(sz)),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                            })
                            .child(format!("{} px", sz as u32)),
                    );
                }
                list.into_any_element()
            }
            ToolbarMenu::TextColor => {
                let apply = actions.on_apply_style.clone();
                let mut list = popup_shell("fmt-color-menu", 36.0, Some(210.0), None, 210.0, theme);
                let mut grid = div().flex().flex_wrap().gap(px(4.0)).w_full();
                for (i, &(_label, hex_opt)) in TEXT_COLOR_SWATCHES.iter().enumerate() {
                    let cb = apply.clone();
                    let swatch_color = hex_opt
                        .and_then(parse_hex_hsla)
                        .unwrap_or(theme.text_primary);
                    let hex_owned = hex_opt.map(ToOwned::to_owned);
                    let selected = active_style.color.as_deref() == hex_opt;
                    grid = grid.child(
                        div()
                            .id(("fmt-color-opt", i))
                            .size(px(20.0))
                            .rounded(px(4.0))
                            .bg(swatch_color)
                            .border_1()
                            .border_color(if selected {
                                theme.accent_primary
                            } else {
                                theme.border_hairline
                            })
                            .cursor_pointer()
                            .hover(move |s| s.border_color(theme.accent_primary))
                            .on_click(move |_, w, cx| {
                                cb(
                                    InlineStylePatch {
                                        color: Some(hex_owned.clone()),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                            }),
                    );
                }
                let hex_input = state.custom_text_hex.clone();
                let apply_hex = actions.on_apply_style.clone();
                let hex_row = div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .w_full()
                    .mt(px(2.0))
                    .child(div().flex_1().child(state.custom_text_hex.clone()))
                    .child(chip_button(
                        "fmt-color-hex-apply",
                        "Apply".to_owned(),
                        false,
                        theme,
                        move |w, cx| {
                            let raw = hex_input.read(cx).content().trim().to_owned();
                            if raw.is_empty() {
                                return;
                            }
                            let normalized = if raw.starts_with('#') {
                                raw
                            } else {
                                format!("#{raw}")
                            };
                            if parse_hex_hsla(&normalized).is_some() {
                                apply_hex(
                                    InlineStylePatch {
                                        color: Some(Some(normalized)),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                            }
                        },
                    ));
                list = list
                    .child(
                        div()
                            .px(px(4.0))
                            .text_size(px(10.5))
                            .text_color(theme.text_muted)
                            .child("Text Color"),
                    )
                    .child(grid)
                    .child(hex_row);
                list.into_any_element()
            }
            ToolbarMenu::Highlight => {
                let apply = actions.on_apply_style.clone();
                let mut list = popup_shell("fmt-hl-menu", 36.0, Some(285.0), None, 210.0, theme);
                let mut grid = div().flex().flex_wrap().gap(px(4.0)).w_full();
                for (i, &(_label, hex_opt)) in HIGHLIGHT_SWATCHES.iter().enumerate() {
                    let cb = apply.clone();
                    let swatch_color = hex_opt
                        .and_then(parse_hex_hsla)
                        .unwrap_or_else(|| rgba(0x00000000).into());
                    let hex_owned = hex_opt.map(ToOwned::to_owned);
                    let selected = active_style.background_color.as_deref() == hex_opt;
                    grid = grid.child(
                        div()
                            .id(("fmt-hl-opt", i))
                            .size(px(20.0))
                            .rounded(px(4.0))
                            .bg(swatch_color)
                            .border_1()
                            .border_color(if selected {
                                theme.accent_primary
                            } else {
                                theme.border_hairline
                            })
                            .cursor_pointer()
                            .hover(move |s| s.border_color(theme.accent_primary))
                            .on_click(move |_, w, cx| {
                                cb(
                                    InlineStylePatch {
                                        background_color: Some(hex_owned.clone()),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                            }),
                    );
                }
                let hex_input = state.custom_highlight_hex.clone();
                let apply_hex = actions.on_apply_style.clone();
                let hex_row = div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .w_full()
                    .mt(px(2.0))
                    .child(div().flex_1().child(state.custom_highlight_hex.clone()))
                    .child(chip_button(
                        "fmt-hl-hex-apply",
                        "Apply".to_owned(),
                        false,
                        theme,
                        move |w, cx| {
                            let raw = hex_input.read(cx).content().trim().to_owned();
                            if raw.is_empty() {
                                return;
                            }
                            let normalized = if raw.starts_with('#') {
                                raw
                            } else {
                                format!("#{raw}")
                            };
                            if parse_hex_hsla(&normalized).is_some() {
                                apply_hex(
                                    InlineStylePatch {
                                        background_color: Some(Some(normalized)),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                            }
                        },
                    ));
                list = list
                    .child(
                        div()
                            .px(px(4.0))
                            .text_size(px(10.5))
                            .text_color(theme.text_muted)
                            .child("Background Highlight"),
                    )
                    .child(grid)
                    .child(hex_row);
                list.into_any_element()
            }
        };
        let animated_popup = div()
            .id(("fmt-popup-anim", active_menu.map(|m| m as usize).unwrap_or(99)))
            .with_spring(
                ("fmt-popup-spring", active_menu.map(|m| m as usize).unwrap_or(99)),
                SpringAnimation::new(FolioSprings::POP).to(1.0).from(0.75),
                |el, v| el.opacity(v),
            )
            .child(popup);
        bar = bar.child(deferred(animated_popup).with_priority(100));
    }

    bar.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_toolbar_exposes_studio_height_and_lucide_menu_icons() {
        assert!((FORMAT_TOOLBAR_HEIGHT - 38.0).abs() < f32::EPSILON);
        assert_eq!(TOOLBAR_MENU_COUNT, 4);
        assert_eq!(toolbar_menu_icon(ToolbarMenu::Font), FolioIcon::Type);
        assert_eq!(toolbar_menu_icon(ToolbarMenu::Size), FolioIcon::ALargeSmall);
        assert_eq!(toolbar_menu_icon(ToolbarMenu::TextColor), FolioIcon::Palette);
        assert_eq!(toolbar_menu_icon(ToolbarMenu::Highlight), FolioIcon::Highlighter);
    }
}

