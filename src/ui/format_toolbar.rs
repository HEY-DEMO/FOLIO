use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gpui::{
    AnimationExt, AnyElement, App, AppContext, Bounds, Context, CursorStyle, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, Image, ImageFormat, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ObjectFit, ParentElement, Pixels, Point, Render,
    SharedString, SpringAnimation, StatefulInteractiveElement, Styled, StyledImage, UTF16Selection,
    Window, canvas, deferred, div, img, px, rgba,
};

use crate::app::actions::{Backspace, Delete, SelectAll};
use crate::app::config::Config;
use crate::app::keymap::EDITOR_KEY_CONTEXT;
use crate::app::theme::{Theme, parse_hex_hsla};
use crate::core::color::{
    HsvColor, brightness_ramp_png_bytes, hex_to_hsv, hs_to_wheel_offset, hsv_to_hex, hsv_to_rgb,
    wheel_disc_png_bytes, wheel_offset_to_hs,
};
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

    pub fn set_content(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.content.as_ref() == text {
            return;
        }
        self.content = text.to_owned().into();
        let len = self.content.len();
        self.selected_range = len..len;
        self.marked_range = None;
        cx.notify();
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorDragTarget {
    Wheel,
    ValueSlider,
}

#[derive(Clone, Copy, Debug)]
pub struct ColorPickerState {
    pub is_highlight: bool,
    pub hsv: HsvColor,
    pub dragging: Option<ColorDragTarget>,
    pub synced_for_menu: Option<ToolbarMenu>,
}

impl Default for ColorPickerState {
    fn default() -> Self {
        Self {
            is_highlight: false,
            hsv: HsvColor::new(212.0, 0.72, 0.96),
            dragging: None,
            synced_for_menu: None,
        }
    }
}

pub struct FormatToolbarState {
    pub active_menu: Option<ToolbarMenu>,
    pub cached_fonts: Vec<String>,
    pub font_search: Entity<ToolbarTextField>,
    pub custom_text_hex: Entity<ToolbarTextField>,
    pub custom_highlight_hex: Entity<ToolbarTextField>,
    pub bar_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub trigger_bounds: [Rc<Cell<Option<Bounds<Pixels>>>>; TOOLBAR_MENU_COUNT],
    pub wheel_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub value_slider_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub color_picker: ColorPickerState,
}

impl FormatToolbarState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            active_menu: None,
            cached_fonts: Vec::new(),
            font_search: cx.new(|cx| ToolbarTextField::new("Search fonts...", cx)),
            custom_text_hex: cx.new(|cx| ToolbarTextField::new("#RRGGBB", cx)),
            custom_highlight_hex: cx.new(|cx| ToolbarTextField::new("#RRGGBB", cx)),
            bar_bounds: Rc::new(Cell::new(None)),
            trigger_bounds: [
                Rc::new(Cell::new(None)),
                Rc::new(Cell::new(None)),
                Rc::new(Cell::new(None)),
                Rc::new(Cell::new(None)),
            ],
            wheel_bounds: Rc::new(Cell::new(None)),
            value_slider_bounds: Rc::new(Cell::new(None)),
            color_picker: ColorPickerState::default(),
        }
    }

    pub fn close_menu(&mut self) {
        self.active_menu = None;
        self.color_picker.dragging = None;
        self.color_picker.synced_for_menu = None;
    }

    pub fn is_dragging_color(&self) -> bool {
        self.color_picker.dragging.is_some()
    }

    pub fn sync_picker_for_menu(
        &mut self,
        menu: ToolbarMenu,
        active_style: &InlineStyle,
        cx: &mut App,
    ) {
        if !matches!(menu, ToolbarMenu::TextColor | ToolbarMenu::Highlight) {
            return;
        }
        if self.color_picker.synced_for_menu == Some(menu) {
            return;
        }
        let is_hl = menu == ToolbarMenu::Highlight;
        let current_hex = if is_hl {
            active_style.background_color.as_deref()
        } else {
            active_style.color.as_deref()
        };
        let fallback = if is_hl {
            HsvColor::new(50.0, 0.46, 1.0)
        } else {
            HsvColor::new(212.0, 0.72, 0.96)
        };
        let hsv = current_hex.and_then(hex_to_hsv).unwrap_or(fallback);
        self.color_picker.is_highlight = is_hl;
        self.color_picker.hsv = hsv;
        self.color_picker.dragging = None;
        self.color_picker.synced_for_menu = Some(menu);
        self.sync_hex_field(cx);
    }

    fn sync_hex_field(&self, cx: &mut App) {
        let hex = hsv_to_hex(self.color_picker.hsv);
        let field = if self.color_picker.is_highlight {
            &self.custom_highlight_hex
        } else {
            &self.custom_text_hex
        };
        field.update(cx, |tf, cx| tf.set_content(&hex, cx));
    }

    pub fn begin_wheel_drag(&mut self, pos: Point<Pixels>, is_highlight: bool, cx: &mut App) {
        self.color_picker.is_highlight = is_highlight;
        self.color_picker.dragging = Some(ColorDragTarget::Wheel);
        self.apply_wheel_position(pos, cx);
    }

    pub fn begin_value_drag(&mut self, pos: Point<Pixels>, is_highlight: bool, cx: &mut App) {
        self.color_picker.is_highlight = is_highlight;
        self.color_picker.dragging = Some(ColorDragTarget::ValueSlider);
        self.apply_slider_position(pos, cx);
    }

    pub fn update_color_drag(&mut self, pos: Point<Pixels>, cx: &mut App) -> bool {
        match self.color_picker.dragging {
            Some(ColorDragTarget::Wheel) => self.apply_wheel_position(pos, cx),
            Some(ColorDragTarget::ValueSlider) => self.apply_slider_position(pos, cx),
            None => false,
        }
    }

    pub fn finish_color_drag(&mut self) -> Option<(bool, String)> {
        self.color_picker.dragging.take()?;
        Some((
            self.color_picker.is_highlight,
            hsv_to_hex(self.color_picker.hsv),
        ))
    }

    fn apply_wheel_position(&mut self, pos: Point<Pixels>, cx: &mut App) -> bool {
        let Some(bounds) = self.wheel_bounds.get() else {
            return false;
        };
        let cx_px = f32::from(bounds.left()) + f32::from(bounds.size.width) * 0.5;
        let cy_px = f32::from(bounds.top()) + f32::from(bounds.size.height) * 0.5;
        let radius = (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.5).max(1.0);
        let (hue_deg, saturation) =
            wheel_offset_to_hs(f32::from(pos.x) - cx_px, f32::from(pos.y) - cy_px, radius);
        let value = if self.color_picker.hsv.value < 0.05 {
            1.0
        } else {
            self.color_picker.hsv.value
        };
        self.color_picker.hsv = HsvColor::new(hue_deg, saturation, value);
        self.sync_hex_field(cx);
        true
    }

    fn apply_slider_position(&mut self, pos: Point<Pixels>, cx: &mut App) -> bool {
        let Some(bounds) = self.value_slider_bounds.get() else {
            return false;
        };
        let width = f32::from(bounds.size.width).max(1.0);
        let v = ((f32::from(pos.x) - f32::from(bounds.left())) / width).clamp(0.0, 1.0);
        self.color_picker.hsv.value = v;
        self.sync_hex_field(cx);
        true
    }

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

pub const POPUP_EDGE_PAD: f32 = 8.0;
pub const COLOR_WHEEL_SIZE: f32 = 152.0;

pub fn menu_popup_width(menu: ToolbarMenu) -> f32 {
    match menu {
        ToolbarMenu::Font => 250.0,
        ToolbarMenu::Size => 148.0,
        ToolbarMenu::TextColor | ToolbarMenu::Highlight => 244.0,
    }
}

/// Computes the horizontal offset (relative to the toolbar left edge) so a dropdown
/// opens directly underneath its trigger button while staying clamped inside the toolbar
/// bounds (preventing overlap with right-side panes such as `PropertiesDrawer`).
pub fn compute_dropdown_left_offset(
    bar_left: f32,
    bar_width: f32,
    trigger_left: f32,
    popup_width: f32,
    edge_pad: f32,
) -> f32 {
    let desired = (trigger_left - bar_left).max(edge_pad);
    if bar_width <= edge_pad * 2.0 {
        return desired;
    }
    let max_left = (bar_width - popup_width - edge_pad).max(edge_pad);
    desired.min(max_left)
}

fn track_bounds(slot: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        move |bounds, _window, _cx| {
            slot.set(Some(bounds));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

fn color_wheel_image() -> Arc<Image> {
    static WHEEL_IMG: OnceLock<Arc<Image>> = OnceLock::new();
    WHEEL_IMG
        .get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, wheel_disc_png_bytes(304))))
        .clone()
}

fn brightness_ramp_image() -> Arc<Image> {
    static RAMP_IMG: OnceLock<Arc<Image>> = OnceLock::new();
    RAMP_IMG
        .get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, brightness_ramp_png_bytes(256))))
        .clone()
}

pub type ToolbarMenuCallback = Arc<dyn Fn(ToolbarMenu, &mut Window, &mut App)>;
pub type ApplyStyleCallback = Arc<dyn Fn(InlineStylePatch, bool, &mut Window, &mut App)>;
pub type ColorDragCallback = Arc<dyn Fn(Point<Pixels>, bool, &mut Window, &mut App)>;
pub type ToolbarActionCallback = Box<dyn Fn(&mut Window, &mut App)>;

fn render_color_range_circle(
    state: &FormatToolbarState,
    is_highlight: bool,
    theme: &Theme,
    on_wheel_down: &ColorDragCallback,
    on_slider_down: &ColorDragCallback,
) -> gpui::AnyElement {
    let hsv = state.color_picker.hsv;
    let hex_label = hsv_to_hex(hsv);
    let preview_color = parse_hex_hsla(&hex_label).unwrap_or(theme.accent_primary);
    let (fr, fg, fb) = hsv_to_rgb(HsvColor::new(hsv.hue_deg, hsv.saturation, 1.0));
    let full_sat_color = rgba((u32::from(fr) << 24) | (u32::from(fg) << 16) | (u32::from(fb) << 8) | 0xff);
    let dim_alpha = ((1.0 - hsv.value.clamp(0.0, 1.0)) * 255.0).round() as u32;
    let scrim_color = rgba(dim_alpha);

    let radius = COLOR_WHEEL_SIZE * 0.5;
    let (hx, hy) = hs_to_wheel_offset(hsv.hue_deg, hsv.saturation, radius - 5.0);
    let marker_size = 14.0_f32;
    let marker_border = if hsv.value > 0.55 {
        rgba(0x111827ee)
    } else {
        rgba(0xf8fafcee)
    };

    let slider_width = state
        .value_slider_bounds
        .get()
        .map(|b| f32::from(b.size.width).max(24.0))
        .unwrap_or(228.0);
    let thumb_size = 12.0_f32;
    let thumb_left = (hsv.value * (slider_width - thumb_size)).clamp(0.0, slider_width - thumb_size);

    let wheel_slot = state.wheel_bounds.clone();
    let slider_slot = state.value_slider_bounds.clone();
    let wheel_cb = on_wheel_down.clone();
    let slider_cb = on_slider_down.clone();

    let wheel_box = div()
        .id(if is_highlight {
            "fmt-hl-wheel"
        } else {
            "fmt-txt-wheel"
        })
        .relative()
        .size(px(COLOR_WHEEL_SIZE))
        .rounded_full()
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, move |ev, w, cx| {
            cx.stop_propagation();
            wheel_cb(ev.position, is_highlight, w, cx);
        })
        .child(track_bounds(wheel_slot))
        .child(
            img(color_wheel_image())
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Contain),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded_full()
                .bg(scrim_color)
                .border_1()
                .border_color(theme.border_subtle),
        )
        .child(
            div()
                .absolute()
                .left(px(radius + hx - marker_size * 0.5))
                .top(px(radius + hy - marker_size * 0.5))
                .size(px(marker_size))
                .rounded_full()
                .bg(preview_color)
                .border_2()
                .border_color(marker_border)
                .shadow_sm(),
        );

    let slider_box = div()
        .id(if is_highlight {
            "fmt-hl-value-slider"
        } else {
            "fmt-txt-value-slider"
        })
        .relative()
        .w_full()
        .h(px(14.0))
        .rounded_full()
        .bg(full_sat_color)
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, move |ev, w, cx| {
            cx.stop_propagation();
            slider_cb(ev.position, is_highlight, w, cx);
        })
        .child(track_bounds(slider_slot))
        .child(
            img(brightness_ramp_image())
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Fill),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded_full()
                .border_1()
                .border_color(theme.border_hairline),
        )
        .child(
            div()
                .absolute()
                .left(px(thumb_left))
                .top(px(1.0))
                .size(px(thumb_size))
                .rounded_full()
                .bg(rgba(0xffffffff))
                .border_2()
                .border_color(rgba(0x111827cc))
                .shadow_sm(),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .w_full()
        .pt(px(4.0))
        .border_t_1()
        .border_color(theme.border_hairline)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(2.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_muted)
                        .child("Color Range Circle"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .size(px(14.0))
                                .rounded_full()
                                .bg(preview_color)
                                .border_1()
                                .border_color(theme.border_subtle),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.text_secondary)
                                .child(hex_label),
                        ),
                ),
        )
        .child(div().flex().justify_center().w_full().child(wheel_box))
        .child(slider_box)
        .into_any_element()
}

pub struct FormatToolbarActions {
    pub on_toggle_menu: ToolbarMenuCallback,
    pub on_apply_style: ApplyStyleCallback,
    pub on_wheel_mouse_down: ColorDragCallback,
    pub on_slider_mouse_down: ColorDragCallback,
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
    icon_chip_button(id, None, Some(label), active, None, theme, on_click)
}

fn icon_chip_button(
    id: &'static str,
    icon: Option<FolioIcon>,
    label: Option<String>,
    active: bool,
    bounds_slot: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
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
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .h(px(26.0))
        .px(px(7.0))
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
    if let Some(slot) = bounds_slot {
        el = el.child(track_bounds(slot));
    }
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

fn popup_shell(id: &'static str, width: f32, theme: &Theme) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(width))
        .p(px(8.0))
        .rounded(px(10.0))
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.border_subtle)
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
}

fn render_color_dropdown(
    state: &FormatToolbarState,
    is_highlight: bool,
    active_hex: Option<&str>,
    theme: &Theme,
    apply: ApplyStyleCallback,
    on_wheel_mouse_down: ColorDragCallback,
    on_slider_mouse_down: ColorDragCallback,
) -> AnyElement {
    let (menu_id, opt_prefix, title, swatches, hex_input, hex_btn_id, width) = if is_highlight {
        (
            "fmt-hl-menu",
            "fmt-hl-opt",
            "Background Highlight",
            HIGHLIGHT_SWATCHES,
            state.custom_highlight_hex.clone(),
            "fmt-hl-hex-apply",
            menu_popup_width(ToolbarMenu::Highlight),
        )
    } else {
        (
            "fmt-color-menu",
            "fmt-color-opt",
            "Text Color",
            TEXT_COLOR_SWATCHES,
            state.custom_text_hex.clone(),
            "fmt-color-hex-apply",
            menu_popup_width(ToolbarMenu::TextColor),
        )
    };

    let mut list = popup_shell(menu_id, width, theme);
    let mut grid = div().flex().flex_wrap().gap(px(4.0)).w_full();
    for (i, &(_label, hex_opt)) in swatches.iter().enumerate() {
        let cb = apply.clone();
        let swatch_color = hex_opt
            .and_then(parse_hex_hsla)
            .unwrap_or_else(|| {
                if is_highlight {
                    rgba(0x00000000).into()
                } else {
                    theme.text_primary
                }
            });
        let hex_owned = hex_opt.map(ToOwned::to_owned);
        let selected = active_hex == hex_opt;
        grid = grid.child(
            div()
                .id((opt_prefix, i))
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
                    let patch = if is_highlight {
                        InlineStylePatch {
                            background_color: Some(hex_owned.clone()),
                            ..Default::default()
                        }
                    } else {
                        InlineStylePatch {
                            color: Some(hex_owned.clone()),
                            ..Default::default()
                        }
                    };
                    cb(patch, true, w, cx);
                }),
        );
    }

    let hex_field_for_apply = hex_input.clone();
    let apply_hex = apply.clone();
    let hex_row = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .w_full()
        .mt(px(2.0))
        .child(div().flex_1().child(hex_input))
        .child(chip_button(
            hex_btn_id,
            "Apply".to_owned(),
            false,
            theme,
            move |w, cx| {
                let raw = hex_field_for_apply.read(cx).content().trim().to_owned();
                if raw.is_empty() {
                    return;
                }
                let normalized = if raw.starts_with('#') {
                    raw
                } else {
                    format!("#{raw}")
                };
                if parse_hex_hsla(&normalized).is_some() {
                    let patch = if is_highlight {
                        InlineStylePatch {
                            background_color: Some(Some(normalized)),
                            ..Default::default()
                        }
                    } else {
                        InlineStylePatch {
                            color: Some(Some(normalized)),
                            ..Default::default()
                        }
                    };
                    apply_hex(patch, false, w, cx);
                }
            },
        ));

    list = list
        .child(
            div()
                .px(px(2.0))
                .text_size(px(10.5))
                .text_color(theme.text_muted)
                .child(title),
        )
        .child(grid)
        .child(render_color_range_circle(
            state,
            is_highlight,
            theme,
            &on_wheel_mouse_down,
            &on_slider_mouse_down,
        ))
        .child(hex_row);
    list.into_any_element()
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
    let toggle_hl = actions.on_toggle_menu.clone();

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
        .gap(px(6.0))
        .w_full()
        .h(px(FORMAT_TOOLBAR_HEIGHT))
        .px(px(10.0))
        .bg(theme.bg_chrome)
        .border_b_1()
        .border_color(theme.border_hairline)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(track_bounds(state.bar_bounds.clone()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    segment_group(theme)
                        .child(icon_chip_button(
                            "fmt-font-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::Font)),
                            Some(font_label),
                            active_menu == Some(ToolbarMenu::Font),
                            Some(state.trigger_bounds[ToolbarMenu::Font as usize].clone()),
                            theme,
                            move |w, cx| toggle_font(ToolbarMenu::Font, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-size-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::Size)),
                            Some(size_label),
                            active_menu == Some(ToolbarMenu::Size),
                            Some(state.trigger_bounds[ToolbarMenu::Size as usize].clone()),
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
                            None,
                            theme,
                            move |w, cx| bold_apply(bold_patch.clone(), true, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-italic-btn",
                            Some(FolioIcon::Italic),
                            None,
                            active_style.italic,
                            None,
                            theme,
                            move |w, cx| italic_apply(italic_patch.clone(), true, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-underline-btn",
                            Some(FolioIcon::Underline),
                            None,
                            active_style.underline,
                            None,
                            theme,
                            move |w, cx| underline_apply(underline_patch.clone(), true, w, cx),
                        )),
                )
                .child(
                    segment_group(theme)
                        .child(icon_chip_button(
                            "fmt-color-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::TextColor)),
                            Some("Color".to_owned()),
                            active_menu == Some(ToolbarMenu::TextColor),
                            Some(state.trigger_bounds[ToolbarMenu::TextColor as usize].clone()),
                            theme,
                            move |w, cx| toggle_color(ToolbarMenu::TextColor, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-highlight-btn",
                            Some(toolbar_menu_icon(ToolbarMenu::Highlight)),
                            Some("Highlight".to_owned()),
                            active_menu == Some(ToolbarMenu::Highlight),
                            Some(state.trigger_bounds[ToolbarMenu::Highlight as usize].clone()),
                            theme,
                            move |w, cx| toggle_hl(ToolbarMenu::Highlight, w, cx),
                        ))
                        .child(icon_chip_button(
                            "fmt-clear-btn",
                            Some(FolioIcon::Eraser),
                            Some("Clear".to_owned()),
                            false,
                            None,
                            theme,
                            move |w, cx| (actions.on_clear_style)(w, cx),
                        )),
                )
                .child(icon_chip_button(
                    "fmt-insert-image-btn",
                    Some(FolioIcon::ImagePlus),
                    Some("Memory".to_owned()),
                    false,
                    None,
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
                None,
                theme,
                move |w, cx| (actions.on_toggle_raw_mode)(w, cx),
            )),
        );

    if let Some(menu) = active_menu {
        let popup_width = menu_popup_width(menu);
        let (bar_left, bar_width) = state
            .bar_bounds
            .get()
            .map(|b| (f32::from(b.left()), f32::from(b.size.width)))
            .unwrap_or((0.0, 900.0));
        let trigger_left = state.trigger_bounds[menu as usize]
            .get()
            .map(|b| f32::from(b.left()))
            .unwrap_or(bar_left + POPUP_EDGE_PAD);
        let left_offset = compute_dropdown_left_offset(
            bar_left,
            bar_width,
            trigger_left,
            popup_width,
            POPUP_EDGE_PAD,
        );

        let popup: AnyElement = match menu {
            ToolbarMenu::Font => {
                let apply = actions.on_apply_style.clone();
                let no_fonts = fonts.is_empty();
                let mut list = popup_shell("fmt-font-menu", popup_width, theme).max_h(px(300.0));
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
                                            true,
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
                let list = popup_shell("fmt-size-menu", popup_width, theme).child(
                    div()
                        .id("fmt-size-list")
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .max_h(px(280.0))
                        .overflow_y_scroll()
                        .children(FONT_SIZES.iter().enumerate().map(|(i, &sz)| {
                            let cb = apply.clone();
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
                                        true,
                                        w,
                                        cx,
                                    );
                                })
                                .child(format!("{} px", sz as u32))
                        })),
                );
                list.into_any_element()
            }
            ToolbarMenu::TextColor => render_color_dropdown(
                state,
                false,
                active_style.color.as_deref(),
                theme,
                actions.on_apply_style.clone(),
                actions.on_wheel_mouse_down.clone(),
                actions.on_slider_mouse_down.clone(),
            ),
            ToolbarMenu::Highlight => render_color_dropdown(
                state,
                true,
                active_style.background_color.as_deref(),
                theme,
                actions.on_apply_style.clone(),
                actions.on_wheel_mouse_down.clone(),
                actions.on_slider_mouse_down.clone(),
            ),
        };
        let animated_popup = div()
            .id(("fmt-popup-anim", menu as usize))
            .absolute()
            .top(px(FORMAT_TOOLBAR_HEIGHT))
            .left(px(left_offset))
            .with_spring(
                ("fmt-popup-spring", menu as usize),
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

    #[test]
    fn dropdown_offset_anchors_to_trigger_and_clamps_before_right_pane() {
        // Trigger near left aligns directly underneath trigger relative to bar.
        assert!((compute_dropdown_left_offset(400.0, 720.0, 412.0, 250.0, 8.0) - 12.0).abs() < 1e-4);
        // Trigger in the middle stays under trigger when plenty of room remains before right pane.
        assert!((compute_dropdown_left_offset(400.0, 720.0, 620.0, 244.0, 8.0) - 220.0).abs() < 1e-4);
        // Trigger near right edge (or narrow editor pane with PropertiesDrawer open) clamps left
        // so popup never crosses bar_width - edge_pad into PropertiesDrawer.
        assert!((compute_dropdown_left_offset(400.0, 460.0, 680.0, 244.0, 8.0) - 208.0).abs() < 1e-4);
    }
}

