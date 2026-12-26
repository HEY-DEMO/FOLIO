use std::collections::HashMap;
use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, Font, FontStyle, FontWeight,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, ParentElement, Pixels, Point,
    ScrollStrategy, ShapedLine, SharedString, Style, Styled, TextRun, UTF16Selection,
    UnderlineStyle, UniformListScrollHandle, Window, canvas, div, fill, point, prelude::*, px,
    relative, size, uniform_list,
};

use crate::app::actions::*;
use crate::app::config::Config;
use crate::app::keymap::EDITOR_KEY_CONTEXT;
use crate::app::theme::Theme;
use crate::core::markdown::TokenKind;
use crate::core::note::Note;

/// Thin GPUI adapter rendering a `Note`'s `TextBuffer` and `DocumentHighlights`.
pub struct EditorView {
    note: Entity<Note>,
    focus_handle: FocusHandle,
    scroll_handle: UniformListScrollHandle,
    marked_range: Option<Range<usize>>,
    line_layouts: HashMap<usize, ShapedLine>,
    line_bounds: HashMap<usize, Bounds<Pixels>>,
    is_selecting: bool,
}

impl Focusable for EditorView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EditorView {
    pub fn new(note: Entity<Note>, cx: &mut Context<Self>) -> Self {
        Self {
            note,
            focus_handle: cx.focus_handle(),
            scroll_handle: UniformListScrollHandle::new(),
            marked_range: None,
            line_layouts: HashMap::new(),
            line_bounds: HashMap::new(),
            is_selecting: false,
        }
    }

    pub fn set_note(&mut self, note: Entity<Note>, window: &mut Window, cx: &mut Context<Self>) {
        self.note = note;
        self.marked_range = None;
        self.line_layouts.clear();
        self.line_bounds.clear();
        self.is_selecting = false;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn scroll_cursor_into_view(&self, cx: &App) {
        let row = self.note.read(cx).buffer().cursor_line_col().0.saturating_sub(1);
        self.scroll_handle
            .scroll_to_item(row, ScrollStrategy::Nearest);
    }

    fn mutate_note(&mut self, window: &Window, cx: &mut Context<Self>, f: impl FnOnce(&mut crate::core::buffer::TextBuffer)) {
        self.note.update(cx, |note, cx| {
            note.mutate_buffer(f);
            cx.notify();
        });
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
        let Some(layout) = self.line_layouts.get(&row) else {
            return line_range.start;
        };
        let local_x = (pos.x - bounds.left()).max(px(0.0));
        let rel_byte = layout.closest_index_for_x(local_x).min(line_range.len());
        line_range.start + rel_byte
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.is_selecting = true;
        window.focus(&self.focus_handle, cx);
        window.request_virtual_keyboard();
        let offset = self.byte_offset_for_mouse(ev.position, cx);
        self.mutate_note(window, cx, |buf| {
            if ev.modifiers.shift {
                buf.select_to(offset);
            } else {
                buf.move_to(offset);
            }
        });
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_selecting {
            return;
        }
        let offset = self.byte_offset_for_mouse(ev.position, cx);
        self.mutate_note(window, cx, |buf| buf.select_to(offset));
    }

    fn on_backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        self.mutate_note(window, cx, |buf| {
            buf.backspace();
        });
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn on_delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        self.mutate_note(window, cx, |buf| {
            buf.delete();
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
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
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

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let config = cx.global::<Config>().clone();
        let line_count = self.note.read(cx).buffer().line_count();
        let editor_entity = cx.entity();
        let focus_handle = self.focus_handle.clone();

        div()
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
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_action(cx.listener(Self::on_backspace))
            .on_action(cx.listener(Self::on_delete))
            .on_action(cx.listener(Self::on_newline))
            .on_action(cx.listener(Self::on_tab))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_redo))
            .on_action(cx.listener(Self::on_cut))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_paste))
            .on_action(cx.listener(|this, _: &SelectAll, window, cx| {
                this.mutate_note(window, cx, |buf| buf.select_all());
            }))
            .on_action(cx.listener(|this, _: &MoveLeft, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_left(false));
            }))
            .on_action(cx.listener(|this, _: &MoveRight, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_right(false));
            }))
            .on_action(cx.listener(|this, _: &MoveUp, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_up(false));
            }))
            .on_action(cx.listener(|this, _: &MoveDown, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_down(false));
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_left(true));
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_right(true));
            }))
            .on_action(cx.listener(|this, _: &SelectUp, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_up(true));
            }))
            .on_action(cx.listener(|this, _: &SelectDown, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_down(true));
            }))
            .on_action(cx.listener(|this, _: &LineHome, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_line_home(false));
            }))
            .on_action(cx.listener(|this, _: &LineEnd, window, cx| {
                this.mutate_note(window, cx, |buf| buf.move_line_end(false));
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
            )
            .child(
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
            )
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

        if focus_handle.is_focused(window)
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
