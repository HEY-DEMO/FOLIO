# Folder Structure & Extension Seams

Recommended layout for v1, where every folder maps to active v1 responsibilities and exposes clean seams for future features.

## Project Tree

```text
notepad/
├── Cargo.toml
├── GLOSSARY.md                     # Canonical domain terms (Note, TextBuffer, Tab, Pane, Window)
├── docs/
│   ├── adr/                        # Architecture Decision Records
│   │   ├── 0001-raw-markdown-text-buffer.md
│   │   ├── 0002-raw-gpui-ui-primitives.md
│   │   └── 0003-gpui-native-executor-over-tokio.md
│   └── blueprints/                 # Architecture & structure references
│       ├── architecture.md
│       └── folder-structure.md
├── tests/                          # Headless integration tests (no GPU window)
│   └── note_workflows.rs           # End-to-end Note open/edit/undo/save/conflict tests
└── src/
    ├── main.rs                     # Bootstrap: GPUI App, Config/Theme globals, keymap, root Window
    ├── lib.rs                      # Re-exports core/storage for integration tests
    │
    ├── core/                       # Pure Rust domain (NO gpui imports)
    │   ├── mod.rs
    │   ├── note.rs                 # Note model: NoteId, Option<PathBuf>, title, last_saved_mtime, TextBuffer
    │   ├── buffer/
    │   │   ├── mod.rs              # TextBuffer wrapping ropey::Rope, dirty flag, LineEnding (LF/CRLF)
    │   │   ├── selection.rs        # Cursor, anchor/head ranges, word/line navigation math
    │   │   └── history.rs          # Undo/redo edit transaction stack
    │   └── markdown/
    │       ├── mod.rs              # Markdown facade hiding pulldown-cmark behind domain types
    │       └── highlight.rs        # Byte-offset syntax highlight spans for raw Markdown
    │
    ├── storage/                    # Persistence & OS boundaries (NO gpui imports)
    │   ├── mod.rs
    │   ├── error.rs                # Typed StorageError (NotFound, InvalidUtf8, ModifiedOnDisk, Io)
    │   ├── file_io.rs              # UTF-8 read/write, LF/CRLF detection & preservation, mtime check
    │   └── platform.rs             # Cross-platform path canonicalization & OS config dir helpers
    │
    ├── app/                        # Application wiring, state & extension seams
    │   ├── mod.rs
    │   ├── actions.rs              # Centralized GPUI actions (NewNote, OpenNote, SaveNote, CloseTab, ...)
    │   ├── keymap.rs               # Cross-platform default keybindings (Cmd on macOS, Ctrl on Win/Linux)
    │   ├── config.rs               # Typed Config struct with compiled defaults (serde-ready for TOML)
    │   ├── theme.rs                # Theme tokens (light/dark palettes, syntax colors, font, spacing)
    │   └── workspace.rs            # Open Tab list, path -> Entity<Note> deduplication map, active Pane
    │
    └── ui/                         # GPUI presentation layer
        ├── mod.rs
        ├── primitives/             # Thin raw-gpui building blocks (button, icon, tab_pill, toast_banner, modal)
        │   └── mod.rs
        ├── window.rs               # Root Window shell: tab bar, main Pane slot, status bar, extension slots
        ├── tab_bar.rs              # Tab strip, dirty indicator, close flow
        ├── editor_view.rs          # Thin GPUI adapter: EntityInputHandler, mouse-to-offset, virtualized scroll
        └── status_bar.rs           # Line/column, word & char count, line-ending badge, file path
```

## Extension Seams (Post-v1 Features)

Add new features by plugging into existing boundaries rather than rewriting `TextBuffer` or `Note`:

| Future Feature | Where It Plugs In | Why It Fits Cleanly |
| --- | --- | --- |
| **Rendered Preview / Split Pane** | `src/core/markdown/ast.rs` + `src/ui/preview_view.rs` | Reuses `pulldown-cmark` behind `markdown` facade; `preview_view` observes the same `Entity<Note>` inside a second `Pane` in `window.rs`. |
| **Find & Replace** | `src/core/buffer/search.rs` + overlay slot in `src/ui/window.rs` | Search runs over `TextBuffer` headlessly; UI only renders the overlay bar and highlights returned byte ranges. |
| **Folder / Workspace Sidebar** | `src/storage/tree.rs` + `src/ui/sidebar.rs` | Plugs into a reserved left layout slot in `window.rs` without changing `Note` or `Tab`. |
| **Command Palette** | `src/ui/command_palette.rs` | Reads directly from centralized `app::actions`. |
| **User `config.toml` & Keymaps** | TOML load/save in `src/storage/platform.rs` | Deserializes straight into `app::config::Config` and overrides compiled defaults. |
| **Live File Watcher / Auto-Drafts** | `src/storage/watcher.rs` (`notify`) or `src/storage/drafts.rs` | Emits disk-change or draft events to `Entity<Note>` without touching `TextBuffer` or `editor_view`. |
