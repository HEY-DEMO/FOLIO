# UI Component Spec & Notesnook + Moodiary Visual Guide

Visual and structural reference for FOLIO's evolved **3-Pane Desktop (`gpui`)** and **Material 3 Android (Jetpack Compose)** interfaces combining **Notesnook** (`apps/web/src/components/` & `apps/mobile/app/screens/`) clarity with **Moodiary** (`moodiary_diary` / `moodiary_media` / `moodiary_lock`) journaling polish while keeping FOLIO's weekly `Sun..Sat` calendar layout intact.

---

## 1. Desktop 3-Pane Workspace (`src/ui/`)

```text
+---------------------------------------------------------------------------------------------+
| [|] [Logo]  Tabs: [Journals] [roadmap.md •] [+]            [Search] [Sync] [Theme] [- [] x] |
+------------+--------------------------+---------------------------------+-------------------+
| Sidebar    | NoteListPane (~280px)    | JournalPane / EditorView        | PropertiesDrawer  |
| (~210px)   | [Search / Sort v / +]    | (Journal: < Sun..Sat > strip +  | (slide-over ~280) |
| - All Notes| +----------------------+ |  Dec 26  Weather  Mood(5)  ★)   | - Pin / Archive   |
| - Journals | | Monthly Activity /   | +-------------------------------+ | - ColorLabel (8)  |
| - Favorites| | Mood Heatmap (grid)  | | FormatToolbar (Font,Size,B,I) | | - Tags (#...)     |
| - Memory   | +----------------------+ | +-----------------------------+ | | - Reminder        |
|   Gallery  | | Pinned               | | | Live Markdown Canvas        | | - Backlinks ([[]) |
| - Archive  | |  * Design Notes      | | | - Clickable checklists      | | - NoteHistory     |
| - Trash    | | Recent               | | | - Callouts, tables          | |   (DiffViewer)    |
|            | |  [Blue] Dec 26   🙂  | | | - Minimal Memory card       | | - Lock / Vault    |
| Tags       | |   "Snippet text..."  | | |   (corner x, edge resize,   | | - Export (.zip)   |
| - #work    | |   #journal #mood     | | |    center 2D square wrap)   | | - Move to Trash   |
| Colors     | |                      | | +-----------------------------+ |                   |
| Folders    | |                      | |                                 |                   |
+------------+--------------------------+---------------------------------+-------------------+
| notes/roadmap.md   |   Ln 14, Col 28   142 words · 890 chars   UTF-8   LF   Synced          |
+---------------------------------------------------------------------------------------------+
```

### Component Responsibilities Mapped to `src/ui/`

| Component | Desktop Module | Android Counterpart | Key Inspiration |
| --- | --- | --- | --- |
| **`Sidebar`** | `src/ui/sidebar.rs` | `ModalNavigationDrawer` in `MainActivity.kt` | Notesnook `navigation-menu`: navigation sections (`All Notes`, `Journals`, `Favorites`, `MemoryGallery`, `Archive`, `Trash`), `#Tag` filter list, `ColorLabel` dots, `FavoriteCategory` & `Folders` tree |
| **`NoteListPane`** | `src/ui/note_list_pane.rs` | `NoteListScreen` / `JournalCalendarScreen` | Notesnook `list-container` + `note`: pinned group on top, sort menu (`Updated`, `Created`, `Title`), search bar, card badges (mood emoji, `ColorLabel` left border strip, lock badge, `#tag` pills, snippet) |
| **`ActivityHeatmap` & `MoodInsights`** | `src/ui/heatmap.rs` | `ActivityHeatmapCard.kt` | Notesnook `monthly-activity-heatmap` + Moodiary `calendar`/`mood_insights`: monthly dot/tile calendar colored by activity & average `Mood`, streak counter, clicking a day focuses that `Journal` |
| **`JournalPane`** | `src/ui/journal_view.rs` | `JournalPane.kt` | **Preserves FOLIO's weekly `Sun..Sat` strip** + `Today` badge, adds optional Moodiary Weather/Location tag chip alongside existing 5-emoji `Mood` picker and `FavoriteCategory` star |
| **`EditorView` + `FormatToolbar`** | `src/ui/editor_view.rs` & `format_toolbar.rs` | `LiveMarkdownEditor.kt` & `RichFormatToolbar.kt` | Word-style Live View (`<!-- folio:meta -->`), clickable checklists, callout blocks, code copy pill, minimal `Memory` card (`×` close, edge resize, middle drag + Square wrap) |
| **`PropertiesDrawer` & `DiffViewer`** | `src/ui/properties_drawer.rs` & `diff_viewer.rs` | `NotePropertiesBottomSheet.kt` | Notesnook `properties` + `diff-viewer`: tag editor, 8-swatch `ColorLabel`, Pin/Archive toggles, `Reminder` scheduler, `Backlink` jump list, `NoteHistory` diff preview & restore, Lock & Export |
| **`MemoryGallery` & Lightbox** | `src/ui/memory_gallery.rs` | `MemoryGalleryScreen.kt` | Moodiary `moodiary_media`: chronological masonry/grid of every `Memory` in `SyncFolder/assets/`, lightbox preview, "Open Source Note" action |
| **`AppLockOverlay` & `VaultModal`** | `src/ui/lock_overlay.rs` | `AppLockScreen.kt` + Android `BiometricPrompt` | Moodiary `moodiary_lock` (`desktop_idle_lock`, `mobile_lock_page`) + Notesnook `unlock` modal |

---

## 2. Layout Geometry & Collapsible Rules

- **Responsive 3-Pane Behavior (Desktop)**:
  - `< 900px` window width or focus mode: `Sidebar` and `NoteListPane` toggle cleanly with toolbar/keyboard shortcuts (`Ctrl+\` for `Sidebar`, `Ctrl+Shift+L` for `NoteListPane`, `Ctrl+I` for `PropertiesDrawer`), keeping the editor spacious.
  - Note Cards (`NoteListPane`): `~72px–88px` height, `10px` radius, `3px` left accent bar for `ColorLabel`, title (`13.5px` medium), 1–2 line body snippet (`12px` `text.secondary`), and bottom meta row (relative date, `#tag` chips, `Mood` emoji, photo/lock indicator).
- **Android Material 3 Adaptation**:
  - Top bar shows active `Folder`/`Tag`/`Journals` label, Drawer toggle, Search, `Properties` (`⋮`), Sync pill, and `AppLock` quick-lock.
  - Bottom or Adaptive Navigation switches seamlessly between **`NoteList` / `Calendar` Feed** -> **Active `Editor` / `Journal`** (preserving the equal-weight 7-day `Sun..Sat` week strip) -> **`MemoryGallery`**.

---

## 3. Extended `Theme` Tokens (Added for Organization & Heatmaps)

Preserves FOLIO's existing Charcoal Dark (`#18181B` canvas, `#1F1F24` chrome, `#60A5FA` accent) and Light (`#FAFAFA` / `#F1F2F4`) base tokens while adding:

| Token | Dark Value | Light Value | Usage |
| --- | --- | --- | --- |
| `bg.list_pane` | `#1B1B20` | `#F6F7F9` | Distinct subtle step between `Sidebar` (`#1F1F24`) and `Editor` (`#18181B`) |
| `bg.card_selected` | `#27272E` | `#FFFFFF` | Active card in `NoteListPane` with `1px` `accent.primary` or `border.hairline` ring |
| `label.red / orange / yellow / green / blue / purple / pink / gray` | Muted saturated palette (`#EF4444`..`#A855F7`) | Accessible contrast equivalents | `ColorLabel` card strips, `#tag` tint chips, and `Mood` heatmap levels `1..5` |
| `diff.added_bg` / `diff.removed_bg` | `#16A34A28` / `#DC262628` | `#16A34A1F` / `#DC26261F` | `NoteHistory` `DiffViewer` line additions and deletions |
