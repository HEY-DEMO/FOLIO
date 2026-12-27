# FOLIO Architecture Blueprint

Cross-platform, file-first Markdown notepad built in Rust with `gpui`.

## Design Baseline

- **Unit of work**: Standalone `.md` files (file-first, no required vault), deduplicated by canonical path across tabs, plus an optional `SyncFolder` mirrored to a private GitHub repository.
- **Editing model**: Raw UTF-8 Markdown `TextBuffer` (`ropey::Rope`) with syntax highlighting (`pulldown-cmark`), normalizing internally to `\n` and preserving each `Note`'s original `LF`/`CRLF` line ending on Save. See [ADR 0001](../adr/0001-raw-markdown-text-buffer.md).
- **Persistence & Sync**: Explicit local save with dirty-state prompt on close and mtime conflict checks, `config.toml` settings persistence, OS keyring / Android Keystore token storage, and dirty-checked Git-over-HTTPS sync via `git2` (launch pull, debounced post-save, manual sync, and bounded close-time flush). See [ADR 0004](../adr/0004-git-https-sync-over-rest-api.md), [ADR 0005](../adr/0005-embedded-git2-over-system-git.md), and [ADR 0009](../adr/0009-pat-only-github-authentication.md).
- **UI strategy**: Raw `gpui` with a thin internal `ui/primitives` module (no external widget crate). See [ADR 0002](../adr/0002-raw-gpui-ui-primitives.md).
- **Async execution**: GPUI's native `BackgroundExecutor` (`cx.spawn`) without `tokio`. See [ADR 0003](../adr/0003-gpui-native-executor-over-tokio.md).

## Layered Dependency Rules

Keep dependencies strictly **one-way** inside a single crate so core logic stays headlessly testable via `cargo test` and easy to split into Cargo workspace crates later if needed:

```text
ui / views  ──►  app (actions, config, theme, workspace state)
   │                    │
   ▼                    ▼
          core (note, buffer, markdown)  ◄──  storage (disk I/O, conflicts)
```

| Layer | Allowed Dependencies | Forbidden Dependencies | Responsibility |
| --- | --- | --- | --- |
| `core` | `std`, `ropey`, `pulldown-cmark`, `thiserror` | `gpui`, `storage`, `app`, `ui` | `Note`, `TextBuffer`, cursor/selection math, undo/redo, Markdown spans |
| `storage` | `std::fs`, `core` types, `thiserror`, `toml`, `git2`, `ureq`, `keyring` | `gpui`, `app`, `ui` | UTF-8 file I/O, `LF`/`CRLF` detection, mtime checks, `config.toml`, OS keyring, GitHub API & `git2` sync |
| `app` | `gpui`, `core`, `storage` | `ui` | Typed `Action`s, cross-platform keymap, `Config`, `Theme`, `Tab`/path deduplication, `SyncCoordinator` |
| `ui` | `gpui`, `app`, `core` | Direct `std::fs` calls | `Window`, `Tab` bar, `EditorView` (`EntityInputHandler`), `Pane` slots, status bar, `SyncModal`, banners/modals |

## State Ownership & Data Flow

- **Shared `Note` entity**: Each open `.md` file (or untitled scratch note) is owned by one GPUI `Entity<Note>`. `Tab`s and `Pane`s reference that `Entity<Note>` rather than owning separate text copies.
- **Path deduplication**: Opening an already-open canonical path focuses its existing `Tab` instead of opening a duplicate buffer.
- **Opening a file**: `Window` dispatches `OpenNote` -> `ui` opens the OS picker -> `storage::file_io` reads on `BackgroundExecutor` -> `app::workspace` deduplicates by path or creates a new `Entity<Note>` + `Tab`.
- **Editing**: Keyboard/IME events enter `ui::editor_view` (`EntityInputHandler`) -> translate into pure `core::buffer` mutations on `Entity<Note>` -> `core::markdown::highlight` computes visible syntax spans -> `EditorView` renders only visible scrolled lines using `Theme` tokens.
- **Saving & errors**: `SaveNote` checks `last_saved_mtime` in `storage::file_io` before writing UTF-8 with the Note's preserved line ending. Non-fatal errors (`thiserror`) surface as a dismissible inline banner/toast; modal prompts appear only for destructive decisions (closing a dirty `Tab`, overwriting an externally modified file).

## Configuration, Theme & Testing

- **Config & Theme**: `app::config::Config` backed by `config.toml` in `app_config_dir()` (storing non-secret editor & `SyncFolder` settings; OAuth/PAT tokens stay in the OS keyring) and `app::theme::Theme` tokens injected via GPUI globals.
- **Testing**: Co-locate `#[cfg(test)]` unit tests inside `core/`, `storage/`, and `app::sync`, and place end-to-end headless workflows (note roundtrip, conflict detection, two-device Git sync & `ConflictCopy`) in `tests/` without requiring a GPU window.
