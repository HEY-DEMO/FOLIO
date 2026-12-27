<p align="center">
  <img src="assets/icon.png" width="112" alt="FOLIO app icon" />
</p>

# FOLIO

A fast, file-first Markdown notepad built in Rust (`gpui`), featuring daily **Journals**, folder and favorite-category organization, raw Markdown syntax highlighting, and automatic sync to a private GitHub repository.

> **Status**: Desktop app (Windows via `gpui`) and Android app (`android/` in Kotlin + Jetpack Compose backed by `folio-core` & `folio-ffi` via UniFFI) are implemented and integrated in the release pipeline (Windows Setup `.exe` + portable `.zip` + universal Android `.apk`). See [ADR 0007](docs/adr/0007-android-jetpack-compose-with-rust-uniffi.md) and [ADR 0008](docs/adr/0008-android-app-private-syncfolder-and-workmanager.md).

## Features

- **Daily Journals**: Starts on a Sunday–Saturday week strip (`journals/YYYY-MM-DD.md`) with a top 1–5 **Mood** rating stored in clean YAML frontmatter (`mood: N`), favorite toggle, 1.5s idle auto-save, and an empty-journal Save/Discard prompt when switching dates.
- **File-First Notes & Folders**: Open any standalone `.md` file or organize notes inside folders inside your `SyncFolder` (`+ Folder`, `+ Note`). Duplicate opens focus the existing `Tab`.
- **Collapsible Left Sidebar**: Smoothly slides open (`Ctrl+B` / `Cmd+B`) with `<` / `>` tab history navigation, full-text `Search`, custom **FavoriteCategory** groups (`Default` + user-created categories), and folder trees.
- **Raw Markdown Editor**: Built on `ropey::Rope` (`TextBuffer`) and `pulldown-cmark` with undo/redo, `UTF-8` validation, `LF`/`CRLF` preservation, external disk modification checks, and dark/light `Theme` presets.
- **Private GitHub Sync (`git2` over HTTPS)**:
  - Connects via **GitHub OAuth Device Flow** or a **Fine-Grained Personal Access Token (PAT)** stored in the OS keyring (`keyring`).
  - Automatically creates or links your private GitHub notes repository (`markdown-notepad-notes` by default).
  - Syncs on launch, after saving, every 60 seconds (retrying every 20 seconds when offline), manually, and before window close.
  - Overlapping remote edits are saved safely as sibling **`ConflictCopy`** files (`<name>.conflict-<timestamp>.md`) without Git conflict markers.

## Architecture & Docs

- **Domain Language**: [GLOSSARY.md](GLOSSARY.md)
- **System Blueprint**: [docs/blueprints/architecture.md](docs/blueprints/architecture.md)
- **UI Spec**: [docs/blueprints/ui-guide.md](docs/blueprints/ui-guide.md)
- **Architecture Decision Records**: [docs/adr/](docs/adr/)

```text
Desktop (src/, gpui) ──► folio-core (Note, TextBuffer, Markdown, Journal, Sidebar, git2 Sync)
Android (android/, Compose) ──► folio-ffi (UniFFI) ──┘
```

## Getting Started

### Desktop Prerequisites & Run

- Rust toolchain (`rustc` / `cargo`, Rust edition 2024)
- Platform build dependencies required by `gpui` and `git2` (`vendored-libgit2` + TLS)

```bash
cargo run --release
```

### Android Build

- Android SDK (`compileSdk 36`, `minSdk 26`), Android NDK, JDK 17, `cargo-ndk`, and Rust targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`)

```bash
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build -p folio-ffi --release --locked
cd android && ./gradlew assembleRelease
```

### GitHub OAuth (Optional)

Users can sign in with a **Fine-Grained Personal Access Token (PAT)** directly in the app's **GitHub Login / Sync** modal without any extra configuration.

To enable one-click **GitHub OAuth Device Flow** at compile time, export your OAuth App's public Client ID before building:

```bash
# PowerShell
$env:NOTEPAD_GITHUB_CLIENT_ID = "your_oauth_app_client_id"
cargo build --release
```

```bash
# macOS / Linux
NOTEPAD_GITHUB_CLIENT_ID="your_oauth_app_client_id" cargo build --release
```

No OAuth secrets or tokens are ever stored in source control or `config.toml`; user tokens are saved exclusively in the OS credential manager.

## Testing

The core buffer, Markdown highlighter, journal logic, sidebar scanner, and two-device Git sync workflows are headlessly tested without requiring a GPU window:

```bash
cargo clippy --workspace --all-targets
cargo test --workspace
cd android && ./gradlew testDebugUnitTest compileDebugKotlin
```

## Keyboard Shortcuts

Use `Cmd` on macOS and `Ctrl` on Windows/Linux:

| Action | Shortcut |
| --- | --- |
| New Note | `Ctrl+T` / `Ctrl+N` (`Cmd+T` / `Cmd+N`) |
| Open Note | `Ctrl+O` (`Cmd+O`) |
| Save / Save As | `Ctrl+S` / `Ctrl+Shift+S` |
| Toggle Sidebar | `Ctrl+B` (`Cmd+B`) |
| Sync Now | `Ctrl+Shift+G` |
| Navigate Back / Forward | `Alt+Left` / `Alt+Right` |
| Close / Next / Prev Tab | `Ctrl+W` / `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Undo / Redo | `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y` |

## License

Licensed under the [MIT License](LICENSE).
