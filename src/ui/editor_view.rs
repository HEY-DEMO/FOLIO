use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClipboardEntry, ClipboardItem, Context, CursorStyle, Element,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, ExternalPaths, FocusHandle,
    Focusable, Font, FontStyle, FontWeight, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, PaintQuad, ParentElement, Pixels, Point, Render, ScrollHandle,
    ScrollStrategy, ShapedLine, SharedString, StatefulInteractiveElement, Style, Styled, TextRun,
    UTF16Selection, UnderlineStyle, UniformListScrollHandle, Window, canvas, div, fill, img, point,
    prelude::*, px, relative, rgb, rgba, size, uniform_list,
};

use crate::app::actions::*;
use crate::app::config::Config;
use crate::app::journal::default_notes_folder;
use crate::app::keymap::EDITOR_KEY_CONTEXT;
use crate::app::theme::{Theme, parse_hex_hsla};
use crate::core::markdown::{
    ActiveTypingStyle, CalloutKind, DocBlock, FencedCodeBlock, ImageAlign, ImageResizeHandle,
    ImageWrap, InlineStyle, InlineStylePatch, LineRegion, MEMORY_MAX_HEIGHT, MarkdownTableBlock,
    RichTextLine, StyledRun, TableAlign, TokenKind, VisualLine, apply_inline_style,
    apply_text_edit_preserving_meta, clear_inline_style, compute_memory_resize,
    extract_fenced_code_blocks, extract_markdown_tables, insert_image_at, live_backspace,
    live_delete, live_delete_word_left, live_delete_word_right, live_line_end, live_line_home,
    live_move_left, live_move_right, live_move_word_left, live_move_word_right, live_snap_offset,
    move_image_anchor, parse_rich_blocks, remove_image_anchor, serialize_image_tag,
    split_folio_meta, square_wrap_regions_min, toggle_checklist_at_offset,
    update_image_attrs_with_height, visible_byte_range_after_edit, wrap_line_with_schedule,
};
use crate::core::buffer::selection::Selection;
use crate::core::note::{Note, NoteId};
use crate::storage::platform::canonical_path_key;
use crate::storage::assets::{
    MemoryImageSource, image_dimensions, is_supported_image_path, resolve_markdown_asset_path,
    save_memory_image,
};

use super::icons::{FolioIcon, lucide_icon};
use super::journal_view::EDITORIAL_MAX_WIDTH;

pub type AssetSavedCallback = Arc<dyn Fn(PathBuf, &mut Window, &mut App)>;
pub type WikiLinkCallback = Arc<dyn Fn(String, &mut Window, &mut App)>;

fn wikilink_target_at_byte(text: &str, offset: usize) -> Option<String> {
    let clamped = offset.min(text.len());
    let line_start = text[..clamped].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[clamped..]
        .find('\n')
        .map_or(text.len(), |i| clamped + i);
    let line = &text[line_start..line_end];
    let rel = clamped - line_start;

    let mut search = 0usize;
    while let Some(open_rel) = line[search..].find("[[") {
        let open = search + open_rel;
        if let Some(close_rel) = line[open + 2..].find("]]") {
            let close = open + 2 + close_rel + 2;
            if rel >= open && rel <= close {
                let inner = &line[open + 2..open + 2 + close_rel];
                if !inner.contains('[') {
                    let target = inner.split_once('|').map_or(inner, |(t, _)| t).trim();
                    if !target.is_empty() {
                        return Some(target.to_owned());
                    }
                }
            }
            search = close;
        } else {
            break;
        }
    }
    None
}

#[derive(Clone, Debug)]
struct DraggedMemory {
    raw_range: Range<usize>,
    alt: String,
    disk_path: Option<PathBuf>,
    width: Option<u32>,
    height: Option<u32>,
    align: ImageAlign,
    wrap: ImageWrap,
}

#[derive(Clone, Debug)]
struct ResizedMemory {
    raw_range: Range<usize>,
    handle: ImageResizeHandle,
    start_width: f32,
    start_height: f32,
    start_has_custom_height: bool,
    align: ImageAlign,
    x_percent: u8,
    wrap: ImageWrap,
}

struct DragResizeGhost;

impl Render for DragResizeGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

struct DragMemoryGhost {
    alt: String,
    path: Option<PathBuf>,
}

impl Render for DragMemoryGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let mut card = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(theme.bg_chrome)
            .border_1()
            .border_color(theme.accent_primary)
            .shadow_lg();
        if let Some(p) = &self.path {
            card = card.child(
                img(p.clone())
                    .size(px(36.0))
                    .object_fit(ObjectFit::Cover)
                    .rounded(px(4.0)),
            );
        }
        card.child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_primary)
                .child(format!("Moving: {}", if self.alt.is_empty() { "Memory" } else { &self.alt })),
        )
    }
}

#[derive(Clone, Debug)]
struct SegmentMap {
    raw_range: Range<usize>,
}

#[derive(Clone)]
struct RichPieceGeom {
    map: SegmentMap,
    x: f32,
    width: f32,
    shaped: ShapedLine,
    visual_line: usize,
}

#[derive(Clone)]
struct RichRowGeom {
    pieces: Vec<RichPieceGeom>,
    line_height: Pixels,
    visual_line_count: usize,
}

impl Default for RichRowGeom {
    fn default() -> Self {
        Self {
            pieces: Vec::new(),
            line_height: px(1.0),
            visual_line_count: 0,
        }
    }
}

/// Thin GPUI adapter rendering a `Note`'s `TextBuffer` in Live Block mode or Raw Markdown mode.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum NoteStyleKey {
    Path(PathBuf),
    Scratch(NoteId),
}

pub const CARET_BLINK_INTERVAL: Duration = Duration::from_millis(530);

#[derive(Clone, Debug)]
struct CaretBlinkState {
    focused: bool,
    visible: bool,
    last_reset: Instant,
}

impl CaretBlinkState {
    fn new(now: Instant) -> Self {
        Self {
            focused: false,
            visible: false,
            last_reset: now,
        }
    }

    fn set_focused(&mut self, focused: bool, now: Instant) -> bool {
        if focused == self.focused {
            return false;
        }
        self.focused = focused;
        self.visible = focused;
        self.last_reset = now;
        focused
    }

    fn reset_visible(&mut self, now: Instant) {
        self.visible = true;
        self.last_reset = now;
    }

    fn step_or_wait(&mut self, now: Instant) -> Result<bool, Duration> {
        if !self.focused {
            self.visible = false;
            return Ok(false);
        }
        let elapsed = now.saturating_duration_since(self.last_reset);
        if elapsed < CARET_BLINK_INTERVAL {
            return Err(CARET_BLINK_INTERVAL - elapsed);
        }
        self.visible = !self.visible;
        self.last_reset = now;
        Ok(self.visible)
    }

    fn is_visible(&self) -> bool {
        self.focused && self.visible
    }

    fn is_focused(&self) -> bool {
        self.focused
    }
}

pub struct EditorView {
    note: Entity<Note>,
    focus_handle: FocusHandle,
    scroll_handle: UniformListScrollHandle,
    flow_scroll: ScrollHandle,
    marked_range: Option<Range<usize>>,
    line_layouts: HashMap<usize, ShapedLine>,
    line_bounds: HashMap<usize, Bounds<Pixels>>,
    rich_geom: HashMap<usize, RichRowGeom>,
    is_selecting: bool,
    active_typing: ActiveTypingStyle,
    /// Keeps an explicit toolbar selection alive when clicking elsewhere in the note before typing.
    style_armed: bool,
    saved_typing_styles: HashMap<NoteStyleKey, ActiveTypingStyle>,
    pub raw_mode: bool,
    pub sync_folder: Option<PathBuf>,
    pub fallback_folder: PathBuf,
    pub on_asset_saved: Option<AssetSavedCallback>,
    pub on_open_wikilink: Option<WikiLinkCallback>,
    drag_x_percent: Option<u8>,
    resize_start: Option<Point<Pixels>>,
    resize_preview: Option<(Range<usize>, u32, Option<u32>)>,
    image_dims: HashMap<PathBuf, (u32, u32)>,
    last_flow_width: Option<f32>,
    caret_blink: CaretBlinkState,
    blink_loop_active: bool,
    _focus_sub: Option<gpui::Subscription>,
}

impl Focusable for EditorView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EditorView {
    pub fn new(note: Entity<Note>, cx: &mut Context<Self>) -> Self {
        let sync_folder = cx.global::<Config>().sync.sync_folder.clone();
        Self {
            note,
            focus_handle: cx.focus_handle(),
            scroll_handle: UniformListScrollHandle::new(),
            flow_scroll: ScrollHandle::new(),
            marked_range: None,
            line_layouts: HashMap::new(),
            line_bounds: HashMap::new(),
            rich_geom: HashMap::new(),
            is_selecting: false,
            active_typing: ActiveTypingStyle::default(),
            style_armed: false,
            saved_typing_styles: HashMap::new(),
            raw_mode: false,
            sync_folder,
            fallback_folder: default_notes_folder(),
            on_asset_saved: None,
            on_open_wikilink: None,
            drag_x_percent: None,
            resize_start: None,
            resize_preview: None,
            image_dims: HashMap::new(),
            last_flow_width: None,
            caret_blink: CaretBlinkState::new(Instant::now()),
            blink_loop_active: false,
            _focus_sub: None,
        }
    }

    pub fn configure_assets(
        &mut self,
        sync_folder: Option<PathBuf>,
        fallback_folder: PathBuf,
        on_asset_saved: Option<AssetSavedCallback>,
    ) {
        self.sync_folder = sync_folder;
        self.fallback_folder = fallback_folder;
        self.on_asset_saved = on_asset_saved;
    }

    pub fn configure_wikilinks(&mut self, on_open_wikilink: Option<WikiLinkCallback>) {
        self.on_open_wikilink = on_open_wikilink;
    }

    pub fn toggle_checklist_at(&mut self, line_offset: usize, _window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.note.read(cx).buffer().text();
        let Some((updated, changed_range)) = toggle_checklist_at_offset(&raw, line_offset) else {
            return;
        };
        let replacement = &updated[changed_range.clone()];
        self.note.update(cx, |note, cx| {
            note.mutate_buffer(|buf| {
                buf.replace_range(Some(changed_range), replacement);
            });
            cx.notify();
        });
        cx.notify();
    }

    pub fn jump_to_offset(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        self.caret_blink.reset_visible(Instant::now());
        self.note.update(cx, |note, cx| {
            note.mutate_buffer(|buf| buf.move_to(offset));
            cx.notify();
        });
        if !self.style_armed {
            self.refresh_active_typing(cx);
        }
        cx.notify();
    }

    fn sync_caret_focus(
        &mut self,
        focused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        self.caret_blink.set_focused(focused, now);
        if !focused || self.blink_loop_active {
            return;
        }
        self.blink_loop_active = true;
        cx.spawn_in(window, async move |this, cx| {
            let mut wait = CARET_BLINK_INTERVAL;
            loop {
                cx.background_executor().timer(wait).await;
                let next_wait = this.update_in(cx, |this, window, cx| {
                    if !this.focus_handle.is_focused(window) || !this.caret_blink.is_focused() {
                        this.caret_blink.set_focused(false, Instant::now());
                        this.blink_loop_active = false;
                        cx.notify();
                        return None;
                    }
                    match this.caret_blink.step_or_wait(Instant::now()) {
                        Ok(_) => {
                            cx.notify();
                            Some(CARET_BLINK_INTERVAL)
                        }
                        Err(remaining) => Some(remaining.max(Duration::from_millis(10))),
                    }
                });
                match next_wait {
                    Ok(Some(d)) => wait = d,
                    _ => break,
                }
            }
        })
        .detach();
    }

    fn style_key_for_note(note: &Note) -> NoteStyleKey {
        match &note.path {
            Some(path) => NoteStyleKey::Path(canonical_path_key(path)),
            None => NoteStyleKey::Scratch(note.id),
        }
    }

    pub fn set_note(&mut self, note: Entity<Note>, window: &mut Window, cx: &mut Context<Self>) {
        let prev_key = Self::style_key_for_note(self.note.read(cx));
        self.saved_typing_styles
            .insert(prev_key, self.active_typing.clone());
        self.note = note;
        self.marked_range = None;
        self.line_layouts.clear();
        self.line_bounds.clear();
        self.rich_geom.clear();
        self.is_selecting = false;
        self.style_armed = false;
        self.drag_x_percent = None;
        self.resize_start = None;
        self.resize_preview = None;
        let next_key = Self::style_key_for_note(self.note.read(cx));
        self.active_typing = self
            .saved_typing_styles
            .get(&next_key)
            .cloned()
            .unwrap_or_default();
        self.refresh_active_typing(cx);
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub fn toggle_raw_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.raw_mode = !self.raw_mode;
        self.line_layouts.clear();
        self.line_bounds.clear();
        self.rich_geom.clear();
        self.style_armed = false;
        self.refresh_active_typing(cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    /// Style shown by `FormatToolbar` indicators for the cursor or selection.
    pub fn active_style(&self, cx: &App) -> InlineStyle {
        let buf = self.note.read(cx).buffer();
        if buf.selection().is_empty() {
            self.active_typing.style.clone()
        } else {
            ActiveTypingStyle::at_selection(&buf.text(), buf.selection().range()).style
        }
    }

    fn refresh_active_typing(&mut self, cx: &App) {
        let buf = self.note.read(cx).buffer();
        let sel = buf.selection();
        let offset = if sel.is_empty() {
            buf.cursor_offset()
        } else {
            sel.range().start
        };
        self.active_typing.sync_on_cursor_move(&buf.text(), offset);
    }

    pub fn apply_style_patch(
        &mut self,
        patch: &InlineStylePatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sel = self.note.read(cx).buffer().selection().range();
        if sel.is_empty() {
            self.active_typing.apply_patch(patch);
            self.style_armed = true;
            cx.notify();
            return;
        }
        self.style_armed = false;
        let raw = self.note.read(cx).buffer().text();
        let updated = apply_inline_style(&raw, sel.clone(), patch);
        if updated != raw {
            let new_sel = visible_byte_range_after_edit(&raw, sel, &updated);
            self.replace_whole_text_selection(&updated, new_sel, window, cx);
            self.active_typing.apply_patch(patch);
            cx.notify();
        }
    }

    pub fn clear_selection_style(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sel = self.note.read(cx).buffer().selection().range();
        if sel.is_empty() {
            self.active_typing.clear();
            self.style_armed = true;
            cx.notify();
            return;
        }
        self.style_armed = false;
        let raw = self.note.read(cx).buffer().text();
        let updated = clear_inline_style(&raw, sel.clone());
        if updated != raw {
            let new_sel = visible_byte_range_after_edit(&raw, sel, &updated);
            self.replace_whole_text_selection(&updated, new_sel, window, cx);
            self.active_typing.clear();
            cx.notify();
        }
    }

    pub fn insert_image_from_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let note_path = self.note.read(cx).path.clone();
        let sync_folder = cx.global::<Config>().sync.sync_folder.clone().or(self.sync_folder.clone());
        let saved = save_memory_image(
            MemoryImageSource::FilePath(path),
            note_path.as_deref(),
            sync_folder.as_deref(),
            &self.fallback_folder,
        )
        .map_err(|e| e.to_string())?;
        let markup = serialize_image_tag(
            &saved.markdown_src,
            &saved.alt,
            Some(320),
            ImageAlign::Center,
            50,
            ImageWrap::Square,
        );
        let raw = self.note.read(cx).buffer().text();
        let cursor = self.note.read(cx).buffer().cursor_offset();
        let (updated, new_range) = insert_image_at(&raw, cursor, &markup);
        self.replace_whole_text(&updated, Some(new_range.end), window, cx);
        if let Some(cb) = &self.on_asset_saved {
            cb(saved.disk_path, window, cx);
        }
        Ok(())
    }

    pub fn insert_image_bytes(
        &mut self,
        bytes: &[u8],
        stem_hint: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let note_path = self.note.read(cx).path.clone();
        let sync_folder = cx.global::<Config>().sync.sync_folder.clone().or(self.sync_folder.clone());
        let saved = save_memory_image(
            MemoryImageSource::EncodedBytes { bytes, stem_hint },
            note_path.as_deref(),
            sync_folder.as_deref(),
            &self.fallback_folder,
        )
        .map_err(|e| e.to_string())?;
        let markup = serialize_image_tag(
            &saved.markdown_src,
            &saved.alt,
            Some(320),
            ImageAlign::Center,
            50,
            ImageWrap::Square,
        );
        let raw = self.note.read(cx).buffer().text();
        let cursor = self.note.read(cx).buffer().cursor_offset();
        let (updated, new_range) = insert_image_at(&raw, cursor, &markup);
        self.replace_whole_text(&updated, Some(new_range.end), window, cx);
        if let Some(cb) = &self.on_asset_saved {
            cb(saved.disk_path, window, cx);
        }
        Ok(())
    }

    fn replace_whole_text(
        &mut self,
        updated: &str,
        new_cursor: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mutate_note(window, cx, |buf| {
            let len = buf.len_bytes();
            buf.replace_range(Some(0..len), updated);
            if let Some(pos) = new_cursor {
                buf.move_to(pos);
            }
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn replace_whole_text_selection(
        &mut self,
        updated: &str,
        new_sel: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mutate_note(window, cx, |buf| {
            let len = buf.len_bytes();
            buf.replace_range(Some(0..len), updated);
            buf.set_selection(Selection::new(new_sel.start, new_sel.end));
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn move_memory_to_with_x(
        &mut self,
        dragged: &DraggedMemory,
        target_byte: Option<usize>,
        x_override: Option<u8>,
        force_square: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.note.read(cx).buffer().text();
        let x_pct = x_override.or(self.drag_x_percent);
        self.drag_x_percent = None;

        let (moved_raw, moved_range) = match target_byte {
            Some(target)
                if target < dragged.raw_range.start || target > dragged.raw_range.end =>
            {
                move_image_anchor(&raw, dragged.raw_range.clone(), target)
            }
            _ => (raw, dragged.raw_range.clone()),
        };

        let next_wrap = if force_square {
            ImageWrap::Square
        } else {
            dragged.wrap
        };
        if let Some(x) = x_pct {
            let (updated, final_range) = update_image_attrs_with_height(
                &moved_raw,
                moved_range,
                dragged.width,
                dragged.height,
                dragged.align,
                x,
                next_wrap,
            );
            self.replace_whole_text(&updated, Some(final_range.end), window, cx);
        } else {
            self.replace_whole_text(&moved_raw, Some(moved_range.end), window, cx);
        }
    }

    fn cached_image_dims(&mut self, path: Option<&Path>) -> Option<(u32, u32)> {
        let p = path?;
        if let Some(&dims) = self.image_dims.get(p) {
            return Some(dims);
        }
        let dims = image_dimensions(p)?;
        self.image_dims.insert(p.to_path_buf(), dims);
        Some(dims)
    }

    fn scroll_cursor_into_view(&self, cx: &App) {
        if self.raw_mode {
            let row = self.note.read(cx).buffer().cursor_line_col().0.saturating_sub(1);
            self.scroll_handle
                .scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    fn mutate_note(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut crate::core::buffer::TextBuffer),
    ) {
        self.caret_blink.reset_visible(Instant::now());
        self.note.update(cx, |note, cx| {
            note.mutate_buffer(f);
            cx.notify();
        });
        if !self.style_armed {
            self.refresh_active_typing(cx);
        }
        window.notify_text_selection_changed(&self.focus_handle);
        self.scroll_cursor_into_view(cx);
        cx.notify();
    }

    fn byte_offset_for_mouse(&self, pos: Point<Pixels>, cx: &App) -> usize {
        let buf = self.note.read(cx).buffer();
        if self.line_bounds.is_empty() {
            return buf.cursor_offset();
        }

        let mut best_row: Option<usize> = None;
        let mut best_dist = f32::MAX;
        for (&row, bounds) in &self.line_bounds {
            if pos.y >= bounds.top() && pos.y <= bounds.bottom() {
                best_row = Some(row);
                break;
            }
            let dist = if pos.y < bounds.top() {
                f32::from(bounds.top() - pos.y)
            } else {
                f32::from(pos.y - bounds.bottom())
            };
            if dist < best_dist {
                best_dist = dist;
                best_row = Some(row);
            }
        }

        let Some(row) = best_row else {
            return buf.cursor_offset();
        };
        let line_range = buf.line_byte_range(row);
        let Some(bounds) = self.line_bounds.get(&row) else {
            return line_range.start;
        };
        let local_x = (pos.x - bounds.left()).max(px(0.0));

        if !self.raw_mode
            && let Some(geom) = self.rich_geom.get(&row)
        {
            if geom.pieces.is_empty() {
                return line_range.start;
            }
            let local_y = (pos.y - bounds.top()).max(px(0.0));
            let vl = ((f32::from(local_y) / f32::from(geom.line_height)).floor() as usize)
                .min(geom.visual_line_count.saturating_sub(1));
            let mut best: Option<(&RichPieceGeom, f32)> = None;
            for p in geom.pieces.iter().filter(|p| p.visual_line == vl) {
                let left = px(p.x);
                let right = left + px(p.width);
                let dist = if local_x < left {
                    f32::from(left - local_x)
                } else if local_x > right {
                    f32::from(local_x - right)
                } else {
                    0.0
                };
                if best.is_none_or(|(_, d)| dist < d) {
                    best = Some((p, dist));
                }
            }
            if let Some((p, _)) = best {
                let rel_x = (local_x - px(p.x)).max(px(0.0));
                let idx = p.shaped.closest_index_for_x(rel_x);
                let mut raw = (p.map.raw_range.start + idx).min(p.map.raw_range.end);
                let raw_text = buf.text();
                while raw > p.map.raw_range.start && !raw_text.is_char_boundary(raw) {
                    raw -= 1;
                }
                return raw;
            }
            return line_range.end;
        }

        let Some(layout) = self.line_layouts.get(&row) else {
            return line_range.start;
        };
        let vis_idx = layout.closest_index_for_x(local_x);
        let rel_byte = vis_idx.min(line_range.len());
        line_range.start + rel_byte
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let prev_sel = self.note.read(cx).buffer().selection().range();
        self.is_selecting = true;
        window.focus(&self.focus_handle, cx);
        self.caret_blink.reset_visible(Instant::now());
        window.request_virtual_keyboard();
        let raw_hit = self.byte_offset_for_mouse(ev.position, cx);
        let offset = if self.raw_mode {
            raw_hit
        } else {
            live_snap_offset(&self.note.read(cx).buffer().text(), raw_hit)
        };
        if (ev.modifiers.control || ev.modifiers.platform)
            && let Some(cb) = self.on_open_wikilink.clone()
        {
            let text = self.note.read(cx).buffer().text();
            if let Some(target) = wikilink_target_at_byte(&text, raw_hit).or_else(|| wikilink_target_at_byte(&text, offset)) {
                self.is_selecting = false;
                cb(target, window, cx);
                return;
            }
        }
        let moved = !prev_sel.is_empty() || prev_sel.start != offset || ev.modifiers.shift;
        self.note.update(cx, |note, cx| {
            note.mutate_buffer(|buf| {
                if ev.modifiers.shift {
                    buf.select_to(offset);
                } else {
                    buf.move_to(offset);
                }
            });
            cx.notify();
        });
        if moved && !self.style_armed {
            self.refresh_active_typing(cx);
        }
        window.notify_text_selection_changed(&self.focus_handle);
        self.scroll_cursor_into_view(cx);
        cx.notify();
    }

    fn commit_memory_resize(
        &mut self,
        resized: &ResizedMemory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preview = self
            .resize_preview
            .as_ref()
            .filter(|(r, _, _)| r == &resized.raw_range)
            .map(|(_, w, h)| (*w, *h));
        self.resize_start = None;
        self.resize_preview = None;
        let Some((new_w, new_h)) = preview else {
            cx.notify();
            return;
        };
        let raw = self.note.read(cx).buffer().text();
        let (updated, final_range) = update_image_attrs_with_height(
            &raw,
            resized.raw_range.clone(),
            Some(new_w),
            new_h,
            resized.align,
            resized.x_percent,
            resized.wrap,
        );
        self.replace_whole_text(&updated, Some(final_range.end), window, cx);
    }

    fn reset_memory_aspect(
        &mut self,
        resized: &ResizedMemory,
        width: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.resize_start = None;
        self.resize_preview = None;
        let raw = self.note.read(cx).buffer().text();
        let (updated, final_range) = update_image_attrs_with_height(
            &raw,
            resized.raw_range.clone(),
            width,
            None,
            resized.align,
            resized.x_percent,
            resized.wrap,
        );
        self.replace_whole_text(&updated, Some(final_range.end), window, cx);
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let had_selection = self.is_selecting
            && !self.note.read(cx).buffer().selection().is_empty();
        self.is_selecting = false;
        self.drag_x_percent = None;
        if had_selection {
            self.style_armed = false;
            self.refresh_active_typing(cx);
        }
        if self.resize_preview.is_some() || self.resize_start.is_some() {
            self.resize_start = None;
            self.resize_preview = None;
            cx.notify();
        }
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_selecting {
            return;
        }
        let raw_hit = self.byte_offset_for_mouse(ev.position, cx);
        let offset = if self.raw_mode {
            raw_hit
        } else {
            live_snap_offset(&self.note.read(cx).buffer().text(), raw_hit)
        };
        if (ev.modifiers.control || ev.modifiers.platform)
            && let Some(cb) = self.on_open_wikilink.clone()
        {
            let text = self.note.read(cx).buffer().text();
            if let Some(target) = wikilink_target_at_byte(&text, raw_hit).or_else(|| wikilink_target_at_byte(&text, offset)) {
                self.is_selecting = false;
                cb(target, window, cx);
                return;
            }
        }
        self.mutate_note(window, cx, |buf| buf.select_to(offset));
    }

    fn on_backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if !self.raw_mode {
            let (raw, sel) = {
                let buf = self.note.read(cx).buffer();
                (buf.text(), buf.selection().range())
            };
            let (updated, new_cursor) = live_backspace(&raw, sel);
            if updated != raw {
                self.replace_whole_text(&updated, Some(new_cursor), window, cx);
            } else {
                self.mutate_note(window, cx, |buf| buf.move_to(new_cursor));
            }
            return;
        }
        self.mutate_note(window, cx, |buf| {
            buf.backspace();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if !self.raw_mode {
            let (raw, sel) = {
                let buf = self.note.read(cx).buffer();
                (buf.text(), buf.selection().range())
            };
            let (updated, new_cursor) = live_delete(&raw, sel);
            if updated != raw {
                self.replace_whole_text(&updated, Some(new_cursor), window, cx);
            } else {
                self.mutate_note(window, cx, |buf| buf.move_to(new_cursor));
            }
            return;
        }
        self.mutate_note(window, cx, |buf| {
            buf.delete();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.raw_mode {
            let (raw, sel) = {
                let buf = self.note.read(cx).buffer();
                (buf.text(), buf.selection().range())
            };
            let (updated, new_cursor) = live_delete_word_left(&raw, sel);
            if updated != raw {
                self.replace_whole_text(&updated, Some(new_cursor), window, cx);
            } else {
                self.mutate_note(window, cx, |buf| buf.move_to(new_cursor));
            }
            return;
        }
        self.mutate_note(window, cx, |buf| {
            buf.delete_word_left();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.raw_mode {
            let (raw, sel) = {
                let buf = self.note.read(cx).buffer();
                (buf.text(), buf.selection().range())
            };
            let (updated, new_cursor) = live_delete_word_right(&raw, sel);
            if updated != raw {
                self.replace_whole_text(&updated, Some(new_cursor), window, cx);
            } else {
                self.mutate_note(window, cx, |buf| buf.move_to(new_cursor));
            }
            return;
        }
        self.mutate_note(window, cx, |buf| {
            buf.delete_word_right();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_newline(&mut self, _: &InsertNewline, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn on_tab(&mut self, _: &InsertTab, window: &mut Window, cx: &mut Context<Self>) {
        let spaces = " ".repeat(cx.global::<Config>().tab_size);
        self.replace_text_in_range(None, &spaces, window, cx);
    }

    fn on_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.mutate_note(window, cx, |buf| {
            buf.undo();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.mutate_note(window, cx, |buf| {
            buf.redo();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_copy(&mut self, _: &Copy, _window: &mut Window, cx: &mut Context<Self>) {
        let buf = self.note.read(cx).buffer();
        let sel = buf.selection();
        if !sel.is_empty() {
            let text = buf.slice_to_string(sel.range());
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn on_cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        let sel = self.note.read(cx).buffer().selection();
        if !sel.is_empty() {
            let text = self.note.read(cx).buffer().slice_to_string(sel.range());
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn on_paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        for entry in item.entries() {
            match entry {
                ClipboardEntry::Image(img_data) => {
                    if self
                        .insert_image_bytes(&img_data.bytes, "clipboard-memory", window, cx)
                        .is_ok()
                    {
                        return;
                    }
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    for p in &paths.0 {
                        if is_supported_image_path(p)
                            && self.insert_image_from_path(p, window, cx).is_ok()
                        {
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(text) = item.text() {
            self.replace_text_in_range(None, &text, window, cx);
        }
    }
}

impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let buf = self.note.read(cx).buffer();
        let start = buf.utf16_to_byte(range_utf16.start);
        let end = buf.utf16_to_byte(range_utf16.end);
        actual_range.replace(buf.byte_to_utf16(start)..buf.byte_to_utf16(end));
        Some(buf.slice_to_string(start..end))
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let buf = self.note.read(cx).buffer();
        let sel = buf.selection();
        let range = sel.range();
        Some(UTF16Selection {
            range: buf.byte_to_utf16(range.start)..buf.byte_to_utf16(range.end),
            reversed: sel.is_reversed(),
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (start, end) = {
            let buf = self.note.read(cx).buffer();
            (
                buf.utf16_to_byte(range_utf16.start),
                buf.utf16_to_byte(range_utf16.end),
            )
        };
        self.mutate_note(window, cx, |buf| {
            buf.set_selection(crate::core::buffer::selection::Selection::new(start, end));
        });
    }

    fn text_length_utf16(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        Some(self.note.read(cx).buffer().len_utf16())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let marked = self.marked_range.as_ref()?;
        let buf = self.note.read(cx).buffer();
        Some(buf.byte_to_utf16(marked.start)..buf.byte_to_utf16(marked.end))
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
        let byte_range = range_utf16
            .map(|r| {
                let buf = self.note.read(cx).buffer();
                buf.utf16_to_byte(r.start)..buf.utf16_to_byte(r.end)
            })
            .or_else(|| self.marked_range.clone());

        // In Live View, route edits through folio:meta preservation whenever active typing has
        // styles, cursor sits inside a span, or the document carries metadata footer spans.
        if new_text == "\n" && !self.active_typing.style.is_empty() {
            // Preserve the user's active font/size/style onto the new line without styling '\n' itself.
            self.active_typing.explicit_override = true;
        }
        if !self.raw_mode && self.marked_range.is_none() {
            let (raw, active_range) = {
                let buf = self.note.read(cx).buffer();
                let sel = buf.selection().range();
                (buf.text(), byte_range.clone().unwrap_or(sel))
            };
            let (body, meta) = split_folio_meta(&raw);
            let clamped_range = active_range.start.min(body.len())..active_range.end.min(body.len());
            let has_meta = !meta.styles.is_empty() || !meta.images.is_empty();
            let styled_typing = !new_text.is_empty()
                && new_text != "\n"
                && clamped_range.is_empty()
                && self.active_typing.should_insert_styled(&raw, clamped_range.start);
            if has_meta || styled_typing {
                let explicit = styled_typing.then_some(&self.active_typing.style);
                let (updated, new_cursor) =
                    apply_text_edit_preserving_meta(&raw, clamped_range, new_text, explicit);
                if styled_typing {
                    self.style_armed = false;
                }
                self.marked_range = None;
                self.replace_whole_text(&updated, Some(new_cursor), window, cx);
                window.notify_text_input_changed(&self.focus_handle);
                return;
            }
        }

        self.marked_range = None;
        self.note.update(cx, |note, cx| {
            note.mutate_buffer(|buf| buf.replace_range(byte_range, new_text));
            cx.notify();
        });
        window.notify_text_input_changed(&self.focus_handle);
        self.scroll_cursor_into_view(cx);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let byte_range = range_utf16
            .map(|r| {
                let buf = self.note.read(cx).buffer();
                buf.utf16_to_byte(r.start)..buf.utf16_to_byte(r.end)
            })
            .or_else(|| self.marked_range.clone());

        self.note.update(cx, |note, cx| {
            note.mutate_buffer(|buf| {
                let start = byte_range
                    .as_ref()
                    .map(|r| r.start)
                    .unwrap_or_else(|| buf.selection().range().start);
                buf.replace_range(byte_range, new_text);
                if !new_text.is_empty() {
                    let inserted_end = buf.cursor_offset();
                    self.marked_range = Some(start..inserted_end);
                } else {
                    self.marked_range = None;
                }
                if let Some(sel_u16) = new_selected_range_utf16 {
                    let base_u16 = buf.byte_to_utf16(start);
                    let s = buf.utf16_to_byte(base_u16 + sel_u16.start);
                    let e = buf.utf16_to_byte(base_u16 + sel_u16.end);
                    buf.set_selection(crate::core::buffer::selection::Selection::new(s, e));
                }
            });
            cx.notify();
        });
        window.notify_text_input_changed(&self.focus_handle);
        self.scroll_cursor_into_view(cx);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let note = self.note.read(cx);
        let buf = note.buffer();
        let start = buf.utf16_to_byte(range_utf16.start);
        let end = buf.utf16_to_byte(range_utf16.end);

        for (&row, line_bounds) in &self.line_bounds {
            let line_range = buf.line_byte_range(row);
            if start >= line_range.start && start <= line_range.end {
                if !self.raw_mode
                    && let Some(geom) = self.rich_geom.get(&row)
                {
                    for p in &geom.pieces {
                        if start <= p.map.raw_range.end && end >= p.map.raw_range.start {
                            let piece_len = p.map.raw_range.end - p.map.raw_range.start;
                            let s = (start.max(p.map.raw_range.start) - p.map.raw_range.start).min(piece_len);
                            let e = (end.max(start).min(p.map.raw_range.end) - p.map.raw_range.start)
                                .min(piece_len)
                                .max(s);
                            let top = line_bounds.top() + geom.line_height * p.visual_line as f32;
                            return Some(Bounds::from_corners(
                                point(
                                    line_bounds.left() + px(p.x) + p.shaped.x_for_index(s),
                                    top,
                                ),
                                point(
                                    line_bounds.left() + px(p.x) + p.shaped.x_for_index(e),
                                    top + geom.line_height,
                                ),
                            ));
                        }
                    }
                    return Some(*line_bounds);
                }
                let layout = self.line_layouts.get(&row)?;
                let rel_start = start - line_range.start;
                let rel_end = end.min(line_range.end) - line_range.start;
                return Some(Bounds::from_corners(
                    point(line_bounds.left() + layout.x_for_index(rel_start), line_bounds.top()),
                    point(line_bounds.left() + layout.x_for_index(rel_end), line_bounds.bottom()),
                ));
            }
        }
        Some(bounds)
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let byte_offset = self.byte_offset_for_mouse(point, cx);
        Some(self.note.read(cx).buffer().byte_to_utf16(byte_offset))
    }
}

fn memory_drop_bar(
    id: (&'static str, usize),
    target_byte: usize,
    editor: Entity<EditorView>,
    theme: &Theme,
) -> AnyElement {
    let accent = theme.accent_primary;
    let ed_drop = editor;
    div()
        .id(id)
        .w_full()
        .h(px(10.0))
        .px(px(76.0))
        .flex()
        .items_center()
        .drag_over::<DraggedMemory>(move |style, _, _, _| {
            style.h(px(16.0)).child_bg_or_transparent(accent)
        })
        .on_drop::<DraggedMemory>(move |dragged, window, cx| {
            cx.stop_propagation();
            let d = dragged.clone();
            ed_drop.update(cx, |this, cx| {
                this.move_memory_to_with_x(&d, Some(target_byte), None, false, window, cx);
            });
        })
        .into_any_element()
}

trait StyleDropExt {
    fn child_bg_or_transparent(self, color: gpui::Hsla) -> Self;
}

impl StyleDropExt for gpui::StyleRefinement {
    fn child_bg_or_transparent(mut self, color: gpui::Hsla) -> Self {
        self.background = Some(color.into());
        self
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        self.sync_caret_focus(is_focused, window, cx);
        self.line_layouts.clear();
        self.line_bounds.clear();
        self.rich_geom.clear();

        let theme = *cx.global::<Theme>();
        let config = cx.global::<Config>().clone();
        let line_count = self.note.read(cx).buffer().line_count();
        let editor_entity = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let sync_folder = config.sync.sync_folder.clone().or(self.sync_folder.clone());
        let note_path = self.note.read(cx).path.clone();

        let ed_ext_drop = editor_entity.clone();
        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(theme.bg_canvas)
            .key_context(EDITOR_KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_drop::<ExternalPaths>(move |paths, window, cx| {
                for p in &paths.0 {
                    if is_supported_image_path(p) {
                        let path = p.clone();
                        ed_ext_drop.update(cx, |this, cx| {
                            let _ = this.insert_image_from_path(&path, window, cx);
                        });
                    }
                }
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_action(cx.listener(Self::on_backspace))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_delete_word_left))
            .on_action(cx.listener(Self::on_delete_word_right))
            .on_action(cx.listener(Self::on_newline))
            .on_action(cx.listener(Self::on_tab))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_redo))
            .on_action(cx.listener(Self::on_cut))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_paste))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.select_all());
                } else {
                    let body_len = split_folio_meta(&this.note.read(cx).buffer().text()).0.len();
                    this.mutate_note(window, cx, |buf| {
                        buf.set_selection(Selection::new(0, body_len));
                    });
                }
            }))
            .on_action(cx.listener(|this, _: &MoveLeft, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_left(false));
                } else {
                    let next = {
                        let buf = this.note.read(cx).buffer();
                        live_move_left(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(next));
                }
            }))
            .on_action(cx.listener(|this, _: &MoveRight, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_right(false));
                } else {
                    let next = {
                        let buf = this.note.read(cx).buffer();
                        live_move_right(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(next));
                }
            }))
            .on_action(cx.listener(|this, _: &MoveWordLeft, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_word_left(false));
                } else {
                    let next = {
                        let buf = this.note.read(cx).buffer();
                        live_move_word_left(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(next));
                }
            }))
            .on_action(cx.listener(|this, _: &MoveWordRight, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_word_right(false));
                } else {
                    let next = {
                        let buf = this.note.read(cx).buffer();
                        live_move_word_right(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(next));
                }
            }))
            .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_up(false));
                if !this.raw_mode {
                    let snapped = {
                        let buf = this.note.read(cx).buffer();
                        live_snap_offset(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(snapped));
                }
            }))
            .on_action(cx.listener(|this, _: &MoveDown, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_down(false));
                if !this.raw_mode {
                    let snapped = {
                        let buf = this.note.read(cx).buffer();
                        live_snap_offset(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(snapped));
                }
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_left(true));
                } else {
                    let (anchor, head) = {
                        let buf = this.note.read(cx).buffer();
                        let anchor = buf.selection().anchor;
                        let head = live_move_left(&buf.text(), buf.cursor_offset());
                        (anchor, head)
                    };
                    this.mutate_note(window, cx, |buf| {
                        buf.set_selection(Selection::new(anchor, head));
                    });
                }
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_right(true));
                } else {
                    let (anchor, head) = {
                        let buf = this.note.read(cx).buffer();
                        let anchor = buf.selection().anchor;
                        let head = live_move_right(&buf.text(), buf.cursor_offset());
                        (anchor, head)
                    };
                    this.mutate_note(window, cx, |buf| {
                        buf.set_selection(Selection::new(anchor, head));
                    });
                }
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_word_left(true));
                } else {
                    let (anchor, head) = {
                        let buf = this.note.read(cx).buffer();
                        let anchor = buf.selection().anchor;
                        let head = live_move_word_left(&buf.text(), buf.cursor_offset());
                        (anchor, head)
                    };
                    this.mutate_note(window, cx, |buf| {
                        buf.set_selection(Selection::new(anchor, head));
                    });
                }
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_word_right(true));
                } else {
                    let (anchor, head) = {
                        let buf = this.note.read(cx).buffer();
                        let anchor = buf.selection().anchor;
                        let head = live_move_word_right(&buf.text(), buf.cursor_offset());
                        (anchor, head)
                    };
                    this.mutate_note(window, cx, |buf| {
                        buf.set_selection(Selection::new(anchor, head));
                    });
                }
            }))
            .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_up(true));
            }))
            .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_down(true));
            }))
            .on_action(cx.listener(|this, _: &LineHome, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_line_home(false));
                } else {
                    let next = {
                        let buf = this.note.read(cx).buffer();
                        live_line_home(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(next));
                }
            }))
            .on_action(cx.listener(|this, _: &LineEnd, window, cx| {
                if this.raw_mode {
                    this.mutate_note(window, cx, |buf| buf.move_line_end(false));
                } else {
                    let next = {
                        let buf = this.note.read(cx).buffer();
                        live_line_end(&buf.text(), buf.cursor_offset())
                    };
                    this.mutate_note(window, cx, |buf| buf.move_to(next));
                }
            }))
            .child(
                canvas(
                    move |_bounds, _window, _cx| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &focus_handle,
                            ElementInputHandler::new(bounds, editor_entity.clone()),
                            cx,
                        );
                    },
                )
                .absolute()
                .inset_0(),
            );

        if self.raw_mode {
            root = root.child(
                uniform_list(
                    "editor-lines",
                    line_count,
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        let note = this.note.read(cx);
                        let cursor_row = note.buffer().cursor_line_col().0.saturating_sub(1);
                        let editor = cx.entity();
                        let line_height = px(config.editor_line_height);

                        range
                            .map(|row| {
                                let is_code_block = note
                                    .highlights()
                                    .line(row)
                                    .is_some_and(|l| l.is_code_block);
                                let is_active_line = row == cursor_row;
                                let row_bg = if is_active_line {
                                    Some(theme.bg_active_line)
                                } else if is_code_block {
                                    Some(theme.bg_code_block)
                                } else {
                                    None
                                };

                                let mut row_div = div()
                                    .id(("editor-row", row))
                                    .flex()
                                    .items_center()
                                    .w_full()
                                    .h(line_height)
                                    .px(px(24.0));
                                if let Some(bg) = row_bg {
                                    row_div = row_div.bg(bg);
                                }

                                row_div
                                    .child(
                                        div()
                                            .w(px(52.0))
                                            .pr(px(16.0))
                                            .flex_shrink_0()
                                            .text_right()
                                            .text_size(px(13.0))
                                            .text_color(if is_active_line {
                                                theme.text_secondary
                                            } else {
                                                theme.text_muted
                                            })
                                            .child(format!("{}", row + 1)),
                                    )
                                    .child(EditorLineElement {
                                        editor: editor.clone(),
                                        row,
                                    })
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.scroll_handle)
                .size_full()
                .py(px(16.0)),
            );
            return root;
        }

        // Live Block Markdown Mode (styled runs + draggable/resizable Memory image blocks)
        let raw_text = self.note.read(cx).buffer().text();
        let body_len = split_folio_meta(&raw_text).0.len();
        let cursor_row = self.note.read(cx).buffer().cursor_line_col().0.saturating_sub(1);
        let blocks = parse_rich_blocks(&raw_text);
        let code_blocks = extract_fenced_code_blocks(&raw_text);
        let tables = extract_markdown_tables(&raw_text);
        let ed = cx.entity();
        let content_w = effective_editor_content_width(
            self.last_flow_width,
            f32::from(window.viewport_size().width),
        );
        let line_h = config.editor_line_height.max(20.0);
        let full_regions = vec![LineRegion {
            x_start: 0.0,
            max_width: content_w,
        }];

        let ed_drag_move = ed.clone();
        let ed_flow_drop = ed.clone();
        let ed_resize_move = ed.clone();
        let ed_resize_drop = ed.clone();
        let end_byte = body_len;
        let col_w = content_w + 100.0;
        let flow_outer = div()
            .id("live-editor-flow")
            .flex_1()
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.flow_scroll)
            .py(px(16.0))
            .flex()
            .flex_col()
            .items_center()
            .on_drag_move::<DraggedMemory>(move |ev, _window, cx| {
                let d_w = ev
                    .drag(cx)
                    .width
                    .unwrap_or(320)
                    .min((content_w * 0.92) as u32)
                    .max(120) as f32;
                let col_left = f32::from(ev.bounds.left())
                    + ((f32::from(ev.bounds.size.width) - col_w).max(0.0) * 0.5);
                let left_pad = col_left + 76.0;
                let free = (content_w - d_w).max(1.0);
                let card_left = f32::from(ev.event.position.x) - left_pad - d_w * 0.5;
                let pct = ((card_left / free) * 100.0).clamp(0.0, 100.0).round() as u8;
                ed_drag_move.update(cx, |this, _| {
                    this.drag_x_percent = Some(pct);
                });
            })
            .on_drag_move::<ResizedMemory>(move |ev, _window, cx| {
                let pos = ev.event.position;
                let d = ev.drag(cx).clone();
                ed_resize_move.update(cx, |this, cx| {
                    let start = *this.resize_start.get_or_insert(pos);
                    let dx = f32::from(pos.x - start.x);
                    let dy = f32::from(pos.y - start.y);
                    let (new_w, new_h) = compute_memory_resize(
                        d.handle,
                        d.start_width,
                        d.start_height,
                        d.start_has_custom_height,
                        dx,
                        dy,
                        content_w,
                    );
                    this.resize_preview = Some((d.raw_range, new_w, new_h));
                    cx.notify();
                });
            })
            .on_drop::<DraggedMemory>(move |dragged, window, cx| {
                let d = dragged.clone();
                ed_flow_drop.update(cx, |this, cx| {
                    this.move_memory_to_with_x(&d, Some(end_byte), None, true, window, cx);
                });
            })
            .on_drop::<ResizedMemory>(move |resized, window, cx| {
                let r = resized.clone();
                ed_resize_drop.update(cx, |this, cx| {
                    this.commit_memory_resize(&r, window, cx);
                });
            });

        let ed_measure = ed.clone();
        let mut flow = div()
            .id("editorial-column")
            .relative()
            .w_full()
            .max_w(px(EDITORIAL_MAX_WIDTH))
            .mx_auto()
            .flex()
            .flex_col()
            .child(
                canvas(
                    move |_bounds, _window, _cx| {},
                    move |bounds, _, _window, cx| {
                        let measured = f32::from(bounds.size.width);
                        if measured > 10.0 {
                            let changed = ed_measure.update(cx, |this, _| {
                                let prev = this.last_flow_width.unwrap_or(0.0);
                                if (measured - prev).abs() > 1.0 {
                                    this.last_flow_width = Some(measured);
                                    true
                                } else {
                                    false
                                }
                            });
                            if changed {
                                let ed_ref = ed_measure.clone();
                                cx.spawn(async move |cx| {
                                    ed_ref.update(cx, |_, cx| cx.notify());
                                })
                                .detach();
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            );

        flow = flow.child(memory_drop_bar(("drop-top", 0), 0, ed.clone(), &theme));

        let mut b_idx = 0usize;
        let mut resume_line_idx = 0usize;
        while b_idx < blocks.len() {
            match blocks[b_idx].clone() {
                DocBlock::Text { lines, .. } => {
                    for line in lines.into_iter().skip(resume_line_idx) {
                        let row = line.raw_line_index;
                        if let Some(tbl) = tables.iter().find(|t| {
                            row >= t.start_line
                                && row <= t.end_line
                                && !(cursor_row >= t.start_line && cursor_row <= t.end_line)
                        }) {
                            if row == tbl.start_line {
                                flow = flow.child(render_table_card(tbl, &theme, ed.clone()));
                            }
                            continue;
                        }
                        if let Some(cb) = code_blocks.iter().find(|c| c.start_line == row) {
                            let code_payload = cb.code_text.clone();
                            let lang_label = cb
                                .language
                                .clone()
                                .unwrap_or_else(|| "code".to_owned());
                            flow = flow.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .w_full()
                                    .px(px(24.0))
                                    .pt(px(4.0))
                                    .child(div().w(px(52.0)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .px(px(10.0))
                                            .py(px(4.0))
                                            .rounded_t(px(8.0))
                                            .bg(theme.bg_code_block)
                                            .border_1()
                                            .border_color(theme.border_subtle)
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .text_color(theme.text_muted)
                                                    .child(lang_label),
                                            )
                                            .child(
                                                div()
                                                    .id(("code-copy", row))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .px(px(7.0))
                                                    .py(px(2.0))
                                                    .rounded(px(5.0))
                                                    .bg(theme.bg_card)
                                                    .border_1()
                                                    .border_color(theme.border_hairline)
                                                    .text_size(px(10.5))
                                                    .text_color(theme.accent_primary)
                                                    .cursor_pointer()
                                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                        cx.stop_propagation();
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(code_payload.clone()),
                                                        );
                                                    })
                                                    .child(lucide_icon(FolioIcon::Copy, 11.0, theme.accent_primary))
                                                    .child("Copy"),
                                            ),
                                    ),
                            );
                        }
                        flow = flow.child(rich_row(
                            row,
                            line,
                            WrapSpec {
                                wrap_lines_count: usize::MAX,
                                wrap_regions: full_regions.clone(),
                                full_regions: full_regions.clone(),
                                content_width: content_w,
                            },
                            row == cursor_row,
                            &theme,
                            ed.clone(),
                        ));
                    }
                    resume_line_idx = 0;
                    b_idx += 1;
                }
                DocBlock::Image {
                    raw_range,
                    src,
                    alt,
                    width,
                    height,
                    align,
                    x_percent,
                    wrap,
                } => {
                    resume_line_idx = 0;
                    let disk_path = resolve_markdown_asset_path(
                        &src,
                        note_path.as_deref(),
                        sync_folder.as_deref(),
                        &self.fallback_folder,
                    );

                    let (eff_width, eff_height) = match self
                        .resize_preview
                        .as_ref()
                        .filter(|(r, _, _)| r == &raw_range)
                    {
                        Some((_, w, h)) => (Some(*w), *h),
                        None => (width, height),
                    };
                    let nat_dims = self.cached_image_dims(disk_path.as_deref());

                    if wrap == ImageWrap::Square {
                        let display_w = eff_width
                            .unwrap_or(320)
                            .min((content_w * 0.92) as u32)
                            .max(120) as f32;
                        let free = (content_w - display_w).max(0.0);
                        let img_left = free * f32::from(x_percent.min(100)) / 100.0;
                        // 18px gutter covers 14px visual margin + card/callout borders so text never touches the card.
                        let regions =
                            square_wrap_regions_min(content_w, display_w, x_percent, 18.0, 140.0);
                        let media_h = match eff_height {
                            Some(h) => (h as f32).clamp(80.0, MEMORY_MAX_HEIGHT),
                            None if disk_path.is_none() => 90.0,
                            None => nat_dims
                                .map(|(nw, nh)| display_w * (nh as f32 / nw.max(1) as f32))
                                .unwrap_or(display_w * 0.72)
                                .min(460.0),
                        };
                        let est_img_h = media_h + 14.0;

                        let mut group = div().relative().w_full().flex().flex_col();
                        let mut text_height = 0.0f32;
                        let mut rem_wrap_h = est_img_h;
                        let mut next_idx = b_idx + 1;
                        let mut next_resume_line = 0usize;
                        let mut last_wrapped_end = raw_range.end;

                        'wrap_blocks: while !regions.is_empty()
                            && next_idx < blocks.len()
                            && rem_wrap_h > 0.0
                        {
                            let DocBlock::Text { lines, .. } = blocks[next_idx].clone() else {
                                break;
                            };
                            let total_lines = lines.len();
                            for (li, line) in lines.into_iter().enumerate() {
                                let row = line.raw_line_index;
                                if should_break_square_wrap_for_line(row, &tables, &code_blocks) {
                                    next_resume_line = li;
                                    break 'wrap_blocks;
                                }
                                let line_max_sz = line
                                    .runs
                                    .iter()
                                    .filter_map(|r| r.style.font_size)
                                    .fold(
                                        config.editor_font_size + heading_boost_for_level(line.heading_level),
                                        f32::max,
                                    );
                                let this_line_h = line_h.max(line_max_sz * 1.5);
                                let wrap_lines_count =
                                    square_wrap_lines_for_height(rem_wrap_h, this_line_h);
                                last_wrapped_end = line.raw_range.end;
                                let visual = wrap_line_for_display_schedule(
                                    window,
                                    &line,
                                    wrap_lines_count,
                                    &regions,
                                    &full_regions,
                                    config.editor_font_size,
                                    &config.editor_font_family,
                                );
                                let used_h = visual.len().max(1) as f32 * this_line_h;
                                text_height += used_h;
                                rem_wrap_h = (rem_wrap_h - used_h).max(0.0);

                                group = group.child(rich_row(
                                    row,
                                    line,
                                    WrapSpec {
                                        wrap_lines_count,
                                        wrap_regions: regions.clone(),
                                        full_regions: full_regions.clone(),
                                        content_width: content_w,
                                    },
                                    row == cursor_row,
                                    &theme,
                                    ed.clone(),
                                ));

                                if rem_wrap_h <= 0.0 && li + 1 < total_lines {
                                    next_resume_line = li + 1;
                                    break 'wrap_blocks;
                                }
                            }
                            next_idx += 1;
                            next_resume_line = 0;
                        }
                        if est_img_h > text_height {
                            group = group.child(div().w_full().h(px(est_img_h - text_height)));
                        }

                        let ed_grp_drop = ed.clone();
                        let self_range = raw_range.clone();
                        group = group.on_drop::<DraggedMemory>(move |dragged, window, cx| {
                            cx.stop_propagation();
                            let d = dragged.clone();
                            let same_card = d.raw_range == self_range;
                            ed_grp_drop.update(cx, |this, cx| {
                                let target = (!same_card).then_some(self_range.start);
                                this.move_memory_to_with_x(&d, target, None, true, window, cx);
                            });
                        });

                        let card = memory_image_card(
                            b_idx,
                            raw_range.clone(),
                            &src,
                            &alt,
                            eff_width,
                            eff_height,
                            media_h,
                            align,
                            x_percent,
                            wrap,
                            disk_path,
                            ed.clone(),
                            &theme,
                        )
                        .w(px(display_w));
                        group = group.child(
                            div()
                                .absolute()
                                .top(px(4.0))
                                .left(px(76.0 + img_left))
                                .child(card),
                        );
                        flow = flow
                            .child(group)
                            .child(memory_drop_bar(
                                ("drop-after", b_idx),
                                last_wrapped_end,
                                ed.clone(),
                                &theme,
                            ));
                        b_idx = next_idx;
                        resume_line_idx = next_resume_line;
                        continue;
                    }

                    let justify_row = |el: gpui::Div| match align {
                        ImageAlign::Left => el.justify_start(),
                        ImageAlign::Center | ImageAlign::Full => el.justify_center(),
                    };
                    let base_w = if align == ImageAlign::Full {
                        content_w
                    } else {
                        eff_width.unwrap_or(500).max(120) as f32
                    };
                    let media_h = match eff_height {
                        Some(h) => (h as f32).clamp(80.0, MEMORY_MAX_HEIGHT),
                        None => nat_dims
                            .map(|(nw, nh)| base_w * (nh as f32 / nw.max(1) as f32))
                            .unwrap_or(base_w * 0.72)
                            .min(460.0),
                    };
                    let mut card = memory_image_card(
                        b_idx,
                        raw_range.clone(),
                        &src,
                        &alt,
                        eff_width,
                        eff_height,
                        media_h,
                        align,
                        x_percent,
                        wrap,
                        disk_path,
                        ed.clone(),
                        &theme,
                    );
                    match align {
                        ImageAlign::Full if eff_width.is_none() => card = card.w_full(),
                        _ => card = card.w(px(base_w)),
                    }
                    let drop_after = raw_range.end;
                    flow = flow
                        .child(
                            justify_row(
                                div()
                                    .flex()
                                    .w_full()
                                    .px(px(76.0))
                                    .py(px(6.0)),
                            )
                            .child(card),
                        )
                        .child(memory_drop_bar(
                            ("drop-after", b_idx),
                            drop_after,
                            ed.clone(),
                            &theme,
                        ));
                    b_idx += 1;
                }
            }
        }

        flow = flow.child(memory_drop_bar(
            ("drop-end", 999999),
            body_len,
            ed,
            &theme,
        ));

        root.child(flow_outer.child(flow))
    }
}

fn heading_boost_for_level(level: u8) -> f32 {
    match level {
        1 => 7.0,
        2 => 4.0,
        3 => 2.0,
        _ => 0.0,
    }
}

#[derive(Clone)]
struct WrapSpec {
    wrap_lines_count: usize,
    wrap_regions: Vec<LineRegion>,
    full_regions: Vec<LineRegion>,
    content_width: f32,
}

fn effective_editor_content_width(measured_flow_width: Option<f32>, viewport_width: f32) -> f32 {
    let raw_col = measured_flow_width
        .map(|w| w.min(EDITORIAL_MAX_WIDTH))
        .unwrap_or_else(|| (viewport_width - 516.0).min(EDITORIAL_MAX_WIDTH));
    (raw_col - 100.0).clamp(200.0, EDITORIAL_MAX_WIDTH - 100.0)
}

fn square_wrap_lines_for_height(rem_wrap_h: f32, line_height: f32) -> usize {
    if rem_wrap_h <= 0.0 {
        0
    } else {
        (rem_wrap_h / line_height.max(1.0)).ceil().max(1.0) as usize
    }
}

fn should_break_square_wrap_for_line(
    row: usize,
    tables: &[MarkdownTableBlock],
    code_blocks: &[FencedCodeBlock],
) -> bool {
    tables
        .iter()
        .any(|t| row >= t.start_line && row <= t.end_line)
        || code_blocks
            .iter()
            .any(|c| row >= c.start_line && row <= c.end_line)
}

fn measure_run_text(
    window: &Window,
    run: &StyledRun,
    text: &str,
    size: f32,
    default_family: &str,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let family = run
        .style
        .font_family
        .as_deref()
        .unwrap_or(default_family)
        .to_owned();
    let mut font = Font {
        family: family.into(),
        ..Font::default()
    };
    if run.bold || run.style.bold {
        font.weight = FontWeight::BOLD;
    }
    if run.italic || run.style.italic {
        font.style = FontStyle::Italic;
    }
    let text_run = TextRun {
        len: text.len(),
        font,
        color: gpui::rgb(0).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(size),
        std::slice::from_ref(&text_run),
        None,
    );
    f32::from(shaped.width())
}

fn wrap_line_for_display_schedule(
    window: &Window,
    line: &RichTextLine,
    wrap_lines_count: usize,
    wrap_regions: &[LineRegion],
    full_regions: &[LineRegion],
    default_size: f32,
    default_family: &str,
) -> Vec<VisualLine> {
    let mut measure = |run: &StyledRun, text: &str, size: f32| {
        measure_run_text(window, run, text, size, default_family)
    };
    wrap_line_with_schedule(
        line,
        wrap_lines_count,
        wrap_regions,
        full_regions,
        default_size,
        &mut measure,
    )
}

fn rich_row(
    row: usize,
    line: RichTextLine,
    wrap: WrapSpec,
    is_active_line: bool,
    theme: &Theme,
    editor: Entity<EditorView>,
) -> impl IntoElement {
    let split_after = line.raw_range.start;
    let ed_drop = editor.clone();
    let accent = theme.accent_primary;
    let mut row_div = div()
        .id(("rich-row", row))
        .flex()
        .items_start()
        .w_full()
        .px(px(24.0))
        .drag_over::<DraggedMemory>(move |style, _, _, _| {
            style.border_t_2().border_color(accent)
        })
        .on_drop::<DraggedMemory>(move |dragged, window, cx| {
            cx.stop_propagation();
            let d = dragged.clone();
            ed_drop.update(cx, |this, cx| {
                this.move_memory_to_with_x(&d, Some(split_after), None, false, window, cx);
            });
        });
    let row_bg = if is_active_line {
        Some(theme.bg_active_line)
    } else if let Some(kind) = line.callout_kind {
        Some(match kind {
            CalloutKind::Note => rgba(0x3b82f618).into(),
            CalloutKind::Tip => rgba(0x22c55e18).into(),
            CalloutKind::Important => rgba(0xa855f718).into(),
            CalloutKind::Warning => rgba(0xf9731618).into(),
            CalloutKind::Caution => rgba(0xef444418).into(),
        })
    } else if line.is_code_block {
        Some(theme.bg_code_block)
    } else {
        None
    };
    if let Some(bg) = row_bg {
        row_div = row_div.bg(bg);
    }
    if let Some(kind) = line.callout_kind {
        let accent_bar: gpui::Hsla = match kind {
            CalloutKind::Note => rgb(0x3b82f6).into(),
            CalloutKind::Tip => rgb(0x22c55e).into(),
            CalloutKind::Important => rgb(0xa855f7).into(),
            CalloutKind::Warning => rgb(0xf97316).into(),
            CalloutKind::Caution => rgb(0xef4444).into(),
        };
        row_div = row_div.border_l_4().border_color(accent_bar);
    }
    let check_opt = line.checklist_checked;
    let check_offset = line.raw_range.start;
    let ed_chk = editor.clone();
    row_div
        .child(
            div()
                .w(px(52.0))
                .pr(px(12.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(5.0))
                .when_some(check_opt, |el, checked| {
                    el.child(
                        div()
                            .id(("chk-box", row))
                            .px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(if checked {
                                theme.bg_card_selected
                            } else {
                                theme.bg_chrome
                            })
                            .border_1()
                            .border_color(if checked {
                                theme.accent_primary
                            } else {
                                theme.border_hairline
                            })
                            .text_size(px(11.0))
                            .text_color(if checked {
                                theme.accent_primary
                            } else {
                                theme.text_secondary
                            })
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                cx.stop_propagation();
                                ed_chk.update(cx, |this, cx| {
                                    this.toggle_checklist_at(check_offset, window, cx);
                                });
                            })
                            .child(if checked { "☑" } else { "☐" }),
                    )
                })
                .child(
                    div()
                        .text_right()
                        .text_size(px(13.0))
                        .text_color(if is_active_line {
                            theme.text_secondary
                        } else {
                            theme.text_muted
                        })
                        .child(format!("{}", row + 1)),
                ),
        )
        .child(RichLineElement {
            editor,
            line,
            wrap,
        })
}

fn render_table_card(
    table: &MarkdownTableBlock,
    theme: &Theme,
    editor: Entity<EditorView>,
) -> AnyElement {
    let jump_offset = table.raw_range.start;
    let alignments = &table.alignments;
    let mut grid = div()
        .flex_1()
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(theme.border_hairline)
        .bg(theme.bg_canvas);

    let mut hdr_row = div()
        .flex()
        .items_center()
        .bg(theme.bg_chrome)
        .border_b_1()
        .border_color(theme.border_hairline);
    for (ci, h) in table.headers.iter().enumerate() {
        let align = alignments.get(ci).copied().unwrap_or(TableAlign::None);
        let mut cell = div()
            .flex_1()
            .min_w_0()
            .px(px(10.0))
            .py(px(6.0))
            .text_size(px(12.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.text_primary)
            .truncate();
        cell = match align {
            TableAlign::Center => cell.text_center(),
            TableAlign::Right => cell.text_right(),
            _ => cell,
        };
        hdr_row = hdr_row.child(cell.child(h.clone()));
    }
    hdr_row = hdr_row.child(
        div()
            .id(("tbl-edit", table.start_line))
            .px(px(8.0))
            .py(px(4.0))
            .mr(px(6.0))
            .rounded(px(4.0))
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(theme.border_hairline)
            .text_size(px(10.5))
            .text_color(theme.accent_primary)
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                editor.update(cx, |this, cx| this.jump_to_offset(jump_offset, window, cx));
            })
            .child("Edit"),
    );
    grid = grid.child(hdr_row);

    for (ri, r) in table.rows.iter().enumerate() {
        let mut row_el = div()
            .flex()
            .items_center()
            .when(ri + 1 < table.rows.len(), |el| {
                el.border_b_1().border_color(theme.border_hairline)
            });
        for (ci, val) in r.iter().enumerate() {
            let align = alignments.get(ci).copied().unwrap_or(TableAlign::None);
            let mut cell = div()
                .flex_1()
                .min_w_0()
                .px(px(10.0))
                .py(px(5.0))
                .text_size(px(12.0))
                .text_color(theme.text_secondary)
                .truncate();
            cell = match align {
                TableAlign::Center => cell.text_center(),
                TableAlign::Right => cell.text_right(),
                _ => cell,
            };
            row_el = row_el.child(cell.child(val.clone()));
        }
        grid = grid.child(row_el);
    }

    div()
        .id(("rich-table", table.start_line))
        .flex()
        .w_full()
        .px(px(24.0))
        .py(px(6.0))
        .child(div().w(px(52.0)).flex_shrink_0())
        .child(grid)
        .into_any_element()
}

fn memory_resize_handle(
    b_idx: usize,
    handle: ImageResizeHandle,
    base: &ResizedMemory,
    width: Option<u32>,
    editor: Entity<EditorView>,
) -> gpui::Stateful<gpui::Div> {
    let (id_tag, cursor) = match handle {
        ImageResizeHandle::Top => ("memory-resize-t", CursorStyle::ResizeUpDown),
        ImageResizeHandle::Bottom => ("memory-resize-b", CursorStyle::ResizeUpDown),
        ImageResizeHandle::Left => ("memory-resize-l", CursorStyle::ResizeLeftRight),
        ImageResizeHandle::Right => ("memory-resize-r", CursorStyle::ResizeLeftRight),
        ImageResizeHandle::TopLeft => ("memory-resize-tl", CursorStyle::ResizeUpRightDownLeft),
        ImageResizeHandle::TopRight => ("memory-resize-tr", CursorStyle::ResizeUpLeftDownRight),
        ImageResizeHandle::BottomLeft => ("memory-resize-bl", CursorStyle::ResizeUpLeftDownRight),
        ImageResizeHandle::BottomRight => ("memory-resize-br", CursorStyle::ResizeUpRightDownLeft),
    };
    let positioned = match handle {
        ImageResizeHandle::Top => div()
            .id((id_tag, b_idx))
            .absolute()
            .top_0()
            .left(px(14.0))
            .right(px(14.0))
            .h(px(10.0)),
        ImageResizeHandle::Bottom => div()
            .id((id_tag, b_idx))
            .absolute()
            .bottom_0()
            .left(px(14.0))
            .right(px(14.0))
            .h(px(10.0)),
        ImageResizeHandle::Left => div()
            .id((id_tag, b_idx))
            .absolute()
            .top(px(14.0))
            .bottom(px(14.0))
            .left_0()
            .w(px(10.0)),
        ImageResizeHandle::Right => div()
            .id((id_tag, b_idx))
            .absolute()
            .top(px(14.0))
            .bottom(px(14.0))
            .right_0()
            .w(px(10.0)),
        ImageResizeHandle::TopLeft => div()
            .id((id_tag, b_idx))
            .absolute()
            .top_0()
            .left_0()
            .size(px(14.0)),
        ImageResizeHandle::TopRight => div()
            .id((id_tag, b_idx))
            .absolute()
            .top_0()
            .right_0()
            .size(px(14.0)),
        ImageResizeHandle::BottomLeft => div()
            .id((id_tag, b_idx))
            .absolute()
            .bottom_0()
            .left_0()
            .size(px(14.0)),
        ImageResizeHandle::BottomRight => div()
            .id((id_tag, b_idx))
            .absolute()
            .bottom_0()
            .right_0()
            .size(px(14.0)),
    };
    let has_custom_height = base.start_has_custom_height;
    let payload = ResizedMemory {
        handle,
        ..base.clone()
    };
    let reset_payload = payload.clone();
    positioned
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |ev, window, cx| {
            cx.stop_propagation();
            if ev.click_count >= 2 && has_custom_height {
                let r = reset_payload.clone();
                editor.update(cx, |this, cx| {
                    this.reset_memory_aspect(&r, width, window, cx);
                });
            }
        })
        .on_drag(payload, |_, _, _, cx| cx.new(|_| DragResizeGhost))
}

#[allow(clippy::too_many_arguments)]
fn memory_image_card(
    b_idx: usize,
    raw_range: Range<usize>,
    src: &str,
    alt: &str,
    width: Option<u32>,
    height: Option<u32>,
    media_height: f32,
    align: ImageAlign,
    x_percent: u8,
    wrap: ImageWrap,
    disk_path: Option<PathBuf>,
    editor: Entity<EditorView>,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let display_w = width.unwrap_or(320).max(120) as f32;
    let display_h = media_height.max(80.0);
    let drag_payload = DraggedMemory {
        raw_range: raw_range.clone(),
        alt: alt.to_owned(),
        disk_path: disk_path.clone(),
        width,
        height,
        align,
        wrap,
    };

    let ed_rm = editor.clone();
    let rm_range = raw_range.clone();
    let hover = theme.bg_tab_hover;

    let media: AnyElement = if let Some(p) = disk_path {
        let mut image_el = img(p).w_full().rounded(px(8.0));
        image_el = if let Some(h) = height {
            image_el
                .h(px((h as f32).clamp(80.0, MEMORY_MAX_HEIGHT)))
                .object_fit(ObjectFit::Fill)
        } else {
            image_el.max_h(px(460.0)).object_fit(ObjectFit::Contain)
        };
        image_el.into_any_element()
    } else {
        div()
            .w_full()
            .h(px(height.unwrap_or(90).max(80) as f32))
            .rounded(px(8.0))
            .bg(theme.bg_canvas)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.0))
            .text_color(theme.text_muted)
            .child(format!("Image not found on disk: {src}"))
            .into_any_element()
    };

    let mut card = div()
        .id(("memory-card", b_idx))
        .relative()
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.border_subtle)
        .overflow_hidden()
        .max_w_full()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .id(("memory-drag-body", b_idx))
                .w_full()
                .cursor(CursorStyle::OpenHand)
                .on_drag(drag_payload, |d, _, _, cx| {
                    cx.new(|_| DragMemoryGhost {
                        alt: d.alt.clone(),
                        path: d.disk_path.clone(),
                    })
                })
                .child(media),
        );

    let base_resize = ResizedMemory {
        raw_range,
        handle: ImageResizeHandle::BottomRight,
        start_width: display_w,
        start_height: display_h,
        start_has_custom_height: height.is_some(),
        align,
        x_percent,
        wrap,
    };

    for handle in [
        ImageResizeHandle::Top,
        ImageResizeHandle::Bottom,
        ImageResizeHandle::Left,
        ImageResizeHandle::Right,
        ImageResizeHandle::TopLeft,
        ImageResizeHandle::TopRight,
        ImageResizeHandle::BottomLeft,
        ImageResizeHandle::BottomRight,
    ] {
        card = card.child(memory_resize_handle(
            b_idx,
            handle,
            &base_resize,
            width,
            editor.clone(),
        ));
    }

    card.child(
        div()
            .id(("img-rm", b_idx))
            .absolute()
            .top(px(6.0))
            .right(px(6.0))
                .size(px(22.0))
                .rounded_full()
                .bg(theme.bg_modal_backdrop)
                .border_1()
                .border_color(theme.border_hairline)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(theme.text_primary)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let r = rm_range.clone();
                    ed_rm.update(cx, |this, cx| {
                        let raw = this.note.read(cx).buffer().text();
                        let (updated, cur) = remove_image_anchor(&raw, r);
                        this.replace_whole_text(&updated, Some(cur), window, cx);
                    });
                })
                .child(lucide_icon(FolioIcon::X, 12.0, theme.text_primary)),
        )
}

struct RichLineElement {
    editor: Entity<EditorView>,
    line: RichTextLine,
    wrap: WrapSpec,
}

impl IntoElement for RichLineElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

struct RichPaintedPiece {
    shaped: ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
}

struct RichPrepaintState {
    pieces: Vec<RichPaintedPiece>,
    highlights: Vec<PaintQuad>,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
    is_blockquote: bool,
    geom: RichRowGeom,
}

impl Element for RichLineElement {
    type RequestLayoutState = ();
    type PrepaintState = RichPrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let cfg = cx.global::<Config>().clone();
        let heading_boost = heading_boost_for_level(self.line.heading_level);
        let max_run_sz = self
            .line
            .runs
            .iter()
            .filter_map(|r| r.style.font_size)
            .fold(cfg.editor_font_size + heading_boost, f32::max);
        let line_height = cfg.editor_line_height.max(max_run_sz * 1.5);
        let full_regions = if self.wrap.full_regions.is_empty() {
            vec![LineRegion {
                x_start: 0.0,
                max_width: self.wrap.content_width.max(1.0),
            }]
        } else {
            self.wrap.full_regions.clone()
        };
        let wrap_regions = if self.wrap.wrap_regions.is_empty() {
            full_regions.clone()
        } else {
            self.wrap.wrap_regions.clone()
        };
        let visual = wrap_line_for_display_schedule(
            window,
            &self.line,
            self.wrap.wrap_lines_count,
            &wrap_regions,
            &full_regions,
            cfg.editor_font_size,
            &cfg.editor_font_family,
        );

        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = px(line_height * visual.len().max(1) as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let theme = *cx.global::<Theme>();
        let config = cx.global::<Config>().clone();
        let editor = self.editor.read(cx);
        let note = editor.note.read(cx);
        let buf = note.buffer();
        let sel = buf.selection();
        let sel_range = sel.range();
        let cursor_row = buf.cursor_line_col().0.saturating_sub(1);

        let heading_boost = heading_boost_for_level(self.line.heading_level);
        let full_regions = if self.wrap.full_regions.is_empty() {
            vec![LineRegion {
                x_start: 0.0,
                max_width: f32::from(bounds.size.width).max(1.0),
            }]
        } else {
            self.wrap.full_regions.clone()
        };
        let wrap_regions = if self.wrap.wrap_regions.is_empty() {
            full_regions.clone()
        } else {
            self.wrap.wrap_regions.clone()
        };
        let visual_lines = wrap_line_for_display_schedule(
            window,
            &self.line,
            self.wrap.wrap_lines_count,
            &wrap_regions,
            &full_regions,
            config.editor_font_size,
            &config.editor_font_family,
        );

        let line_height_px = {
            let max_run_sz = self
                .line
                .runs
                .iter()
                .filter_map(|r| r.style.font_size)
                .fold(config.editor_font_size + heading_boost, f32::max);
            config.editor_line_height.max(max_run_sz * 1.5)
        };
        let line_height = px(line_height_px);

        let mut highlights: Vec<PaintQuad> = Vec::new();
        let mut selection: Vec<PaintQuad> = Vec::new();
        let mut painted: Vec<RichPaintedPiece> = Vec::new();
        let mut geom_pieces: Vec<RichPieceGeom> = Vec::new();
        let mut cursor_quad: Option<PaintQuad> = None;

        struct BuiltPiece {
            x: f32,
            shaped: ShapedLine,
            ascent: Pixels,
            descent: Pixels,
            raw_range: Range<usize>,
        }

        for (vl_idx, vl) in visual_lines.iter().enumerate() {
            let vl_top = bounds.top() + line_height * vl_idx as f32;
            let mut built: Vec<BuiltPiece> = Vec::new();
            for piece in &vl.pieces {
                let run = &self.line.runs[piece.run_index];
                if piece.range.is_empty() {
                    continue;
                }
                let text = &run.visible_text[piece.range.clone()];
                let font_family = run
                    .style
                    .font_family
                    .clone()
                    .unwrap_or_else(|| config.editor_font_family.clone());
                let mut font = Font {
                    family: font_family.into(),
                    ..Font::default()
                };
                if run.bold || run.style.bold {
                    font.weight = FontWeight::BOLD;
                }
                if run.italic || run.style.italic {
                    font.style = FontStyle::Italic;
                }
                let size = run
                    .style
                    .font_size
                    .unwrap_or(config.editor_font_size + heading_boost);
                let bg_hsla = run
                    .style
                    .background_color
                    .as_deref()
                    .and_then(parse_hex_hsla);
                let fg = if let Some(c) = run.style.color.as_deref().and_then(parse_hex_hsla) {
                    c
                } else if let Some(bg) = bg_hsla {
                    if bg.l > 0.62 {
                        gpui::rgb(0x18181b).into()
                    } else {
                        theme.token_color(run.kind)
                    }
                } else {
                    theme.token_color(run.kind)
                };
                let underline = run.style.underline.then_some(UnderlineStyle {
                    color: Some(fg),
                    thickness: px(1.0),
                    wavy: false,
                });
                let inline_bg =
                    (run.kind == TokenKind::InlineCode).then_some(theme.syntax.inline_code_bg);
                let text_run = TextRun {
                    len: text.len(),
                    font,
                    color: fg,
                    background_color: inline_bg,
                    underline,
                    strikethrough: None,
                };
                let shaped = window.text_system().shape_line(
                    SharedString::from(text.to_owned()),
                    px(size),
                    std::slice::from_ref(&text_run),
                    None,
                );
                let ascent = shaped.ascent;
                let descent = shaped.descent;
                let raw_range = (run.raw_range.start + piece.range.start)
                    ..(run.raw_range.start + piece.range.end);

                if let Some(bg) = bg_hsla {
                    highlights.push(fill(
                        Bounds::from_corners(
                            point(bounds.left() + px(piece.x), vl_top + px(2.0)),
                            point(
                                bounds.left() + px(piece.x + piece.width),
                                vl_top + line_height - px(2.0),
                            ),
                        ),
                        bg,
                    ));
                }

                geom_pieces.push(RichPieceGeom {
                    map: SegmentMap {
                        raw_range: raw_range.clone(),
                    },
                    x: piece.x,
                    width: piece.width,
                    shaped: shaped.clone(),
                    visual_line: vl_idx,
                });

                built.push(BuiltPiece {
                    x: piece.x,
                    shaped,
                    ascent,
                    descent,
                    raw_range,
                });
            }
            if built.is_empty() {
                continue;
            }
            let mut max_ascent = 0.0f32;
            let mut max_descent = 0.0f32;
            for b in &built {
                max_ascent = max_ascent.max(f32::from(b.ascent));
                max_descent = max_descent.max(f32::from(b.descent));
            }
            let padding_top = ((line_height_px - max_ascent - max_descent) / 2.0).max(0.0);
            let baseline_y = vl_top + px(padding_top + max_ascent);
            for b in &built {
                let origin_y = baseline_y - b.ascent;
                if !sel_range.is_empty()
                    && sel_range.start < b.raw_range.end
                    && sel_range.end > b.raw_range.start
                {
                    let len = b.raw_range.end - b.raw_range.start;
                    let s = (sel_range.start.max(b.raw_range.start) - b.raw_range.start).min(len);
                    let e = (sel_range.end.min(b.raw_range.end) - b.raw_range.start)
                        .min(len)
                        .max(s);
                    let x1 = bounds.left() + px(b.x) + b.shaped.x_for_index(s);
                    let x2 = bounds.left() + px(b.x) + b.shaped.x_for_index(e);
                    selection.push(fill(
                        Bounds::from_corners(point(x1, vl_top), point(x2, vl_top + line_height)),
                        theme.bg_selection,
                    ));
                }
                if sel.is_empty() && cursor_row == self.line.raw_line_index {
                    let c = buf.cursor_offset();
                    if c >= b.raw_range.start && c <= b.raw_range.end {
                        let local =
                            (c - b.raw_range.start).min(b.raw_range.end - b.raw_range.start);
                        let max_x = (bounds.right() - px(2.0)).max(bounds.left());
                        let cx_pos = (bounds.left() + px(b.x) + b.shaped.x_for_index(local))
                            .clamp(bounds.left(), max_x);
                        cursor_quad = Some(fill(
                            Bounds::new(
                                point(cx_pos, vl_top + px(2.0)),
                                size(px(2.0), line_height - px(4.0)),
                            ),
                            theme.accent_primary,
                        ));
                    }
                }
                painted.push(RichPaintedPiece {
                    shaped: b.shaped.clone(),
                    origin: point(bounds.left() + px(b.x), origin_y),
                    line_height: b.ascent + b.descent,
                });
            }
        }

        if cursor_quad.is_none() && sel.is_empty() && cursor_row == self.line.raw_line_index {
            let c = live_snap_offset(&buf.text(), buf.cursor_offset());
            let mut fallback_pos = None;
            for p in &geom_pieces {
                if c >= p.map.raw_range.start && c <= p.map.raw_range.end {
                    let local = (c - p.map.raw_range.start)
                        .min(p.map.raw_range.end - p.map.raw_range.start);
                    fallback_pos = Some((px(p.x) + p.shaped.x_for_index(local), p.visual_line));
                    break;
                }
            }
            if fallback_pos.is_none() {
                if let Some(last) = geom_pieces.iter().rfind(|p| p.map.raw_range.end <= c) {
                    fallback_pos = Some((px(last.x) + last.shaped.width(), last.visual_line));
                } else if let Some(first) = geom_pieces.first() {
                    fallback_pos = Some((px(first.x), first.visual_line));
                } else {
                    let start_x = if self.wrap.wrap_lines_count > 0 && !wrap_regions.is_empty() {
                        wrap_regions[0].x_start
                    } else {
                        full_regions.first().map_or(0.0, |r| r.x_start)
                    };
                    fallback_pos = Some((px(start_x), 0));
                }
            }
            if let Some((x_off, vl_idx)) = fallback_pos {
                let top = bounds.top() + line_height * vl_idx as f32;
                let max_x = (bounds.right() - px(2.0)).max(bounds.left());
                let cx_pos = (bounds.left() + x_off).clamp(bounds.left(), max_x);
                cursor_quad = Some(fill(
                    Bounds::new(
                        point(cx_pos, top + px(2.0)),
                        size(px(2.0), line_height - px(4.0)),
                    ),
                    theme.accent_primary,
                ));
            }
        }

        RichPrepaintState {
            pieces: painted,
            highlights,
            selection,
            cursor: cursor_quad,
            is_blockquote: self.line.is_blockquote,
            geom: RichRowGeom {
                pieces: geom_pieces,
                line_height,
                visual_line_count: visual_lines.len().max(1),
            },
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = *cx.global::<Theme>();
        let focus_handle = self.editor.read(cx).focus_handle.clone();

        if prepaint.is_blockquote {
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.left() - px(8.0), bounds.top() + px(3.0)),
                    size(px(2.0), bounds.size.height - px(6.0)),
                ),
                theme.text_muted,
            ));
        }

        for hl in prepaint.highlights.drain(..) {
            window.paint_quad(hl);
        }

        for sel in prepaint.selection.drain(..) {
            window.paint_quad(sel);
        }

        for piece in prepaint.pieces.drain(..) {
            let _ = piece.shaped.paint(
                piece.origin,
                piece.line_height,
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            );
        }

        let show_caret = focus_handle.is_focused(window) && self.editor.read(cx).caret_blink.is_visible();
        if show_caret
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }

        let row = self.line.raw_line_index;
        let geom = std::mem::take(&mut prepaint.geom);
        self.editor.update(cx, |editor, _| {
            editor.line_bounds.insert(row, bounds);
            editor.rich_geom.insert(row, geom);
        });
    }
}

struct EditorLineElement {
    editor: Entity<EditorView>,
    row: usize,
}

impl IntoElement for EditorLineElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

struct LinePrepaintState {
    shaped: ShapedLine,
    selection: Option<PaintQuad>,
    cursor: Option<PaintQuad>,
    is_blockquote: bool,
}

impl Element for EditorLineElement {
    type RequestLayoutState = ();
    type PrepaintState = LinePrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let line_height = px(cx.global::<Config>().editor_line_height);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = line_height.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let theme = *cx.global::<Theme>();
        let config = cx.global::<Config>().clone();
        let editor = self.editor.read(cx);
        let marked_range = editor.marked_range.clone();
        let note = editor.note.read(cx);
        let buf = note.buffer();

        let line_text = buf.line_text(self.row);
        let line_range = buf.line_byte_range(self.row);
        let cursor_row = buf.cursor_line_col().0.saturating_sub(1);
        let sel = buf.selection();
        let sel_range = sel.range();

        let line_hl = note.highlights().line(self.row);
        let is_blockquote = line_hl.is_some_and(|l| l.is_blockquote);

        let mut base_font = Font {
            family: config.editor_font_family.clone().into(),
            ..Font::default()
        };
        if let Some(hl) = line_hl
            && hl.is_heading
        {
            base_font.weight = FontWeight::BOLD;
        }

        let runs: Vec<TextRun> = if line_text.is_empty() {
            Vec::new()
        } else if let Some(hl) = line_hl
            && !hl.segments.is_empty()
        {
            hl.segments
                .iter()
                .filter(|seg| seg.range.end > seg.range.start)
                .map(|seg| {
                    let mut font = base_font.clone();
                    if matches!(seg.kind, TokenKind::Strong | TokenKind::Heading) {
                        font.weight = FontWeight::BOLD;
                    } else if seg.kind == TokenKind::Emphasis {
                        font.style = FontStyle::Italic;
                    }

                    let underline = marked_range.as_ref().and_then(|mr| {
                        let abs_start = line_range.start + seg.range.start;
                        let abs_end = line_range.start + seg.range.end;
                        (abs_start < mr.end && abs_end > mr.start).then_some(UnderlineStyle {
                            color: Some(theme.accent_primary),
                            thickness: px(1.0),
                            wavy: false,
                        })
                    });

                    TextRun {
                        len: seg.range.len(),
                        font,
                        color: theme.token_color(seg.kind),
                        background_color: (seg.kind == TokenKind::InlineCode)
                            .then_some(theme.syntax.inline_code_bg),
                        underline,
                        strikethrough: None,
                    }
                })
                .collect()
        } else {
            vec![TextRun {
                len: line_text.len(),
                font: base_font,
                color: theme.text_primary,
                background_color: None,
                underline: None,
                strikethrough: None,
            }]
        };

        let shaped = window.text_system().shape_line(
            SharedString::from(line_text),
            px(config.editor_font_size),
            &runs,
            None,
        );

        let selection = if !sel_range.is_empty()
            && sel_range.start < line_range.end
            && sel_range.end > line_range.start
        {
            let s = sel_range.start.max(line_range.start) - line_range.start;
            let e = sel_range.end.min(line_range.end) - line_range.start;
            Some(fill(
                Bounds::from_corners(
                    point(bounds.left() + shaped.x_for_index(s), bounds.top()),
                    point(bounds.left() + shaped.x_for_index(e), bounds.bottom()),
                ),
                theme.bg_selection,
            ))
        } else {
            None
        };

        let cursor = if sel.is_empty() && cursor_row == self.row {
            let rel = buf
                .cursor_offset()
                .saturating_sub(line_range.start)
                .min(line_range.len());
            let x = shaped.x_for_index(rel);
            Some(fill(
                Bounds::new(
                    point(bounds.left() + x, bounds.top() + px(2.0)),
                    size(px(2.0), bounds.size.height - px(4.0)),
                ),
                theme.accent_primary,
            ))
        } else {
            None
        };

        LinePrepaintState {
            shaped,
            selection,
            cursor,
            is_blockquote,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = *cx.global::<Theme>();
        let line_height = px(cx.global::<Config>().editor_line_height);
        let focus_handle = self.editor.read(cx).focus_handle.clone();

        if prepaint.is_blockquote {
            window.paint_quad(fill(
                Bounds::new(
                    point(bounds.left() - px(8.0), bounds.top() + px(3.0)),
                    size(px(2.0), bounds.size.height - px(6.0)),
                ),
                theme.text_muted,
            ));
        }

        if let Some(sel) = prepaint.selection.take() {
            window.paint_quad(sel);
        }

        let shaped = std::mem::take(&mut prepaint.shaped);
        let _ = shaped.paint(
            bounds.origin,
            line_height,
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );

        let show_caret = focus_handle.is_focused(window) && self.editor.read(cx).caret_blink.is_visible();
        if show_caret
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }

        self.editor.update(cx, |editor, _| {
            editor.line_layouts.insert(self.row, shaped);
            editor.line_bounds.insert(self.row, bounds);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn caret_blink_state_toggles_on_idle_resets_on_input_and_hides_when_unfocused() {
        let t0 = Instant::now();
        let mut blink = CaretBlinkState::new(t0);
        assert!(!blink.is_visible());

        // Gaining focus makes caret visible immediately and schedules a 530ms blink.
        assert!(blink.set_focused(true, t0));
        assert!(blink.is_visible());

        // Before 530ms elapsed, polling asks to wait the remaining duration without toggling.
        assert_eq!(
            blink.step_or_wait(t0 + Duration::from_millis(200)),
            Err(Duration::from_millis(330))
        );
        assert!(blink.is_visible());

        // Typing/moving at 400ms resets the blink timer back to solid visible for another 530ms.
        blink.reset_visible(t0 + Duration::from_millis(400));
        assert!(blink.is_visible());
        assert_eq!(
            blink.step_or_wait(t0 + Duration::from_millis(700)),
            Err(Duration::from_millis(230))
        );
        assert!(blink.is_visible());

        // Once 530ms pass idle, caret toggles off, then back on after another 530ms.
        assert_eq!(
            blink.step_or_wait(t0 + Duration::from_millis(930)),
            Ok(false)
        );
        assert!(!blink.is_visible());
        assert_eq!(
            blink.step_or_wait(t0 + Duration::from_millis(1460)),
            Ok(true)
        );
        assert!(blink.is_visible());

        // Losing focus hides the caret immediately.
        assert!(!blink.set_focused(false, t0 + Duration::from_millis(1500)));
        assert!(!blink.is_visible());
    }

    #[test]
    fn square_wrap_planner_uses_measured_width_actual_line_height_and_breaks_before_tables_or_code() {
        // Measured container width overrides hardcoded viewport assumptions.
        assert_eq!(effective_editor_content_width(Some(684.0), 1200.0), 584.0);
        assert_eq!(effective_editor_content_width(Some(420.0), 1200.0), 320.0);
        assert_eq!(
            effective_editor_content_width(Some(950.0), 1400.0),
            EDITORIAL_MAX_WIDTH - 100.0
        );

        // Wrap line count uses actual line height (e.g., heading 42px), not base 24px.
        assert_eq!(square_wrap_lines_for_height(40.0, 42.0), 1);
        assert_eq!(square_wrap_lines_for_height(0.0, 24.0), 0);
        assert_eq!(square_wrap_lines_for_height(50.0, 24.0), 3);

        let tables = extract_markdown_tables("prose\n\n| A | B |\n|---|---|\n| 1 | 2 |\n");
        let code_blocks = extract_fenced_code_blocks("prose\n```rust\nlet x = 1;\n```\n");
        assert!(!should_break_square_wrap_for_line(0, &tables, &code_blocks));
        assert!(should_break_square_wrap_for_line(2, &tables, &code_blocks));
        assert!(should_break_square_wrap_for_line(1, &[], &code_blocks));
    }
}
