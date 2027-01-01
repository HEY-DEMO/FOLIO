# Raw Markdown Text Buffer with Syntax Highlighting

`Status: superseded by [ADR 0010](0010-live-block-rich-markdown-pane-and-image-assets.md)`

We decided to model the editor around a raw UTF-8 Markdown text buffer with syntax highlighting (and an optional separate preview pane later), rather than an inline Live Preview or a WYSIWYG block/AST editor.

This avoids complex AST-to-cursor synchronization in GPUI during v1 and keeps the core buffer representation simple, deterministic, and easy to maintain while still supporting Markdown-aware features incrementally.
