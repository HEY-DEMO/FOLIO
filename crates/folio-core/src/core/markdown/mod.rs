pub mod blocks;
pub mod highlight;
pub mod layout;
pub mod rich;

pub use blocks::{
    CalloutKind, FencedCodeBlock, MarkdownTableBlock, TableAlign, extract_fenced_code_blocks,
    extract_markdown_tables, parse_callout_header, parse_checklist_marker,
    toggle_checklist_at_offset,
};

pub use highlight::{DocumentHighlights, LineHighlight, LineSegment, TokenKind, highlight_document};
pub use layout::{
    ImageResizeHandle, LineRegion, MEMORY_MAX_HEIGHT, MEMORY_MIN_HEIGHT, MEMORY_MIN_WIDTH,
    VisualLine, VisualPiece, compute_memory_resize, square_wrap_regions, square_wrap_regions_min,
    wrap_line_with_regions, wrap_line_with_schedule,
};
pub use rich::{
    ActiveTypingStyle, DocBlock, FolioMeta, ImageAlign, ImageWrap, InlineStyle, InlineStylePatch,
    MetaImageLayout, MetaStyleSpan, RichTextLine, StyledRun, apply_inline_style,
    apply_text_edit_preserving_meta, clear_inline_style, compose_with_meta, insert_image_at,
    insert_styled_text, live_backspace, live_delete, live_delete_word_left,
    live_delete_word_right, live_line_end, live_line_home, live_move_left, live_move_right,
    live_move_word_left, live_move_word_right, live_snap_offset, move_image_anchor,
    parse_rich_blocks, remove_image_anchor, serialize_image_tag, split_folio_meta,
    update_image_attrs, update_image_attrs_with_height, visible_byte_range_after_edit,
    visible_char_spans,
};
