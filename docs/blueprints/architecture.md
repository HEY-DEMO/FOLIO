# FOLIO Architecture Blueprint

Cross-platform, file-first Markdown notepad & journal built on a shared Rust core (`crates/folio-core`), exposed natively to **Desktop (`src/ui/` GPUI)** and **Android (`crates/folio-ffi` UniFFI + Jetpack Compose)**.

See [ADR 0010](../adr/0010-live-block-rich-markdown-pane-and-image-assets.md), [ADR 0011](../adr/0011-three-pane-notesnook-shell-and-plain-markdown-metadata.md), [ADR 0012](../adr/0012-platform-native-desktop-and-android-ui-shells.md), [UI Guide](ui-guide.md), [Desktop UI Spec](desktop-ui-spec.md), [Android UI Spec](android-ui-spec.md), and [Redesign Slices](../plans/folio-new-look-slices.md).

---

## 1. Design Baseline & Code Provenance

FOLIO combines plain-Markdown GitHub portability with best-in-class open-source UX patterns from **Notesnook** (`streetwriters/notesnook`) and **Moodiary** (`ZhuJHua/moodiary`):

| Capability | Reference Provenance | FOLIO Architectural Owner |
| --- | --- | --- |
| **3-Pane Workspace & Cards** | Notesnook `apps/web/src/components/{navigation-menu,list-container,note,properties}` & `apps/mobile/app/screens/` | Desktop `src/ui/` + Android `ui/components/` fed by `folio-core::index` |
| **Frontmatter Metadata (`pinned`, `color`, `tags`, `archived`, `weather`, `location`, `reminder`)** | Notesnook `packages/core/src/collections/{notes,tags,colors,notebooks,reminders}.ts` | `folio-core::metadata` (YAML frontmatter parser/writer, distinct from `folio:meta` visual footer) |
| **Activity & Mood Heatmap + Insights** | Notesnook `monthly-activity-heatmap` + Moodiary `moodiary_diary/presentation/{calendar,mood_insights}` | `folio-core::analytics` + Desktop `NoteListPane` / Android `JournalCalendarScreen` |
| **`MemoryGallery` Grid & Lightbox** | Moodiary `moodiary_media/presentation/{desktop_media_grid,desktop_media_viewer,mobile_media_page}.dart` | `folio-core::storage::assets` + Desktop/Android `MemoryGallery` view |
| **`Trash`, `NoteHistory` (`DiffViewer`), & `[[Backlinks]]`** | Notesnook `collections/{trash,note-history,relations}.ts` & `components/diff-viewer` | `folio-core::trash`, `folio-core::history`, `folio-core::links` (`.folio/trash/`, `.folio/history/`) |
| **Client-Side Security (`AppLock` & `LockedNote`)** | Notesnook `collections/vaults.ts` (`XChaCha20-Poly1305` + `Argon2`) + Moodiary `moodiary_lock/{app_lock_observer,desktop_idle_lock}` | `folio-core::security` (`argon2`, `chacha20poly1305`) + OS Keyring / Android Biometrics |
| **Live Rich Blocks & Portable Export** | Notesnook editor blocks + Moodiary `moodiary_export` (`fast_zip`) | `folio-core::core::markdown::rich` + `folio-core::export` |
| **Pluggable Cloud Sync (`SyncBackend`)** | Existing `git2` GitHub sync + Moodiary `moodiary_sync` extensibility seam | `folio-core::sync::SyncBackend` trait (GitHub `git2` default; WebDAV/S3 future adapter) |

---

## 2. Layered Dependency Rules & Shared Rust Core

Dependencies flow strictly **one way** so every domain rule, cipher, frontmatter parser, index, trash, diff, and sync transition is headlessly testable via `cargo test` and shared verbatim between Desktop and Android via `folio-ffi`:

```text
Desktop UI (src/ui/ GPUI)  ──┐
                              ├──►  app / FFI (src/app/, crates/folio-ffi)
Android UI (Jetpack Compose) ─┘          │
                                         ▼
              folio-core::{index, metadata, analytics, trash, history, links, security, export}
                                         │
                                         ▼
              folio-core::{core::{buffer, markdown, note}, journal, sidebar, storage, sync}
```

### Markdown Dual-Layer Contract (Never Tangled)

1. **YAML Frontmatter (`---\n...\n---`)**: Semantic document properties (`mood`, `weather`, `location`, `pinned`, `archived`, `color`, `tags`, `reminder`, `locked`, `kdf`, `cipher`, `salt`, `nonce`, `deleted_at`, `original_path`). Preserved cleanly when editing on GitHub.com.
2. **Markdown Body**: Human-readable `.md` prose, `- [ ]` checklists, `> [!NOTE]` callouts, tables, `[[Backlink]]`s, and `![alt](assets/img.png)` links (or base64 ciphertext block `<!-- folio:locked -->` when `locked: true`).
3. **Visual Footer (`<!-- folio:meta {"v":1,...} -->`)**: Byte-offset rich spans (`font-family`, `font-size`, colors, highlights) and `Memory` image positioning (`w`, `x`, `wrap`), completely stripped from word counts and raw reading unless needed.

### Hidden Folder & Local Cache Layout inside `SyncFolder`

- `journals/YYYY-MM-DD.md` — Daily `Journal`s
- `assets/` — Auto-resized (`<= 1920px`) `Memory` images & attachments
- `.folio/trash/` — Soft-deleted notes & folder metadata (30-day default auto-purge, Git-synced)
- `.folio/history/<note-key>/` — Timestamped JSON/Markdown revision snapshots (max 25 per note, Git-synced)
- `<app_data_dir>/index.json` — Local-only fast rebuildable search, tag, color, backlink, heatmap, and media cache (never committed to Git)

---

## 3. Six Vertical Delivery Slices (TDD-Ready)

Each slice delivers end-to-end value across **Rust (`folio-core` + tests) -> `folio-ffi` (UniFFI + unit tests) -> Desktop (`gpui`) -> Android (Compose + Robolectric/Unit tests)** before moving on:

| Slice | Goal | Core / Storage Modules | Desktop & Android UI | Definition of Done |
| --- | --- | --- | --- | --- |
| **1. 3-Pane Shell & Index** | Notesnook 3-pane layout + `ActivityHeatmap` keeping weekly `Journal` strip | `folio-core::index`, `folio-core::analytics` | Collapsible `Sidebar` + `NoteListPane` (cards + `ActivityHeatmap`) + `Journal`/`Editor` `Pane` (`Sun..Sat` strip kept) + `PropertiesDrawer` skeleton; Android 3-screen M3 nav | Index builds cleanly in `<50ms`; clicking calendar/heatmap/cards opens notes on Desktop & Android |
| **2. Tags, Colors, Pins, Archive, Sort** | Core Notesnook organization across files | `folio-core::metadata` (YAML frontmatter parser/writer) | `Tags` & `Colors` sidebar filters, `Archive` view, pin-to-top grouping, sort dropdown, `#tag` autocomplete, inline `ColorLabel` swatch + Weather/Location chips on Journals | Frontmatter edits preserve Markdown body & `folio:meta` spans intact; search/filter passes cross-device sync |
| **3. Trash, NoteHistory & Backlinks** | Zero data-loss recovery + wiki graph | `folio-core::trash`, `folio-core::history`, `folio-core::links` | `Trash` view (`Restore` / `Delete Forever` / `Empty Trash`), `DiffViewer` in `PropertiesDrawer` (restore any of 25 revisions), `[[Note]]` click-navigation & `Backlink`s list | Deleted notes sync to `.folio/trash/`; overlapping edits + history snapshots pass headless Git sync tests |
| **4. MoodInsights, MemoryGallery & Reminders** | Moodiary emotional analytics, visual media roll & habits | `folio-core::analytics::mood`, `storage::assets` scanner, `folio-core::reminders` | `MoodInsights` distribution/streaks card, `MemoryGallery` grid + zoom Lightbox (`assets/` linked to notes), daily Journal + Note `Reminder`s (Android `WorkManager` + Desktop banner) | Opening any photo jumps to its `Journal`/`Note`; Android notifications fire & open target note/date |
| **5. Rich Live Blocks & Portable Export** | Interactive editing + ZIP/HTML/MD export | `folio-core::markdown::rich` blocks, `folio-core::export` | Clickable `- [ ]` checklists, `> [!callout]` cards, fenced code copy pill, clean Markdown tables in Live View, plus `.md` / `.html` / full `.zip` asset backup export | Clicking checklist updates Markdown byte offset atomically with undo/redo; ZIP export bundles referenced `assets/` |
| **6. AppLock, LockedNote & `SyncBackend`** | Client-side zero-knowledge encryption & sync abstraction | `folio-core::security` (`Argon2id` + `XChaCha20-Poly1305`), `sync::SyncBackend` trait | Launch/Idle `AppLock` PIN (+ Android `BiometricPrompt` & `FLAG_SECURE`), per-note Lock/Unlock Vault dialog pushing ciphertext to GitHub, clean `SyncBackend` seam ready for WebDAV/S3 | Locked notes push ciphertext only to GitHub while keeping title/tags filterable; wrong Vault key cleanly errors without corrupting disk |
