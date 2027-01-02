# FOLIO UI Deduplication & Settings Hub Plan

Following `/grill-with-docs` decisions after completing the `folio-new-look` redesign:

## Core Principles
1. **Single Owner Per Control**: Every user action has one unmistakable home across both Desktop and Android shells.
2. **One Categorized Settings Hub (`Settings`, Gear Icon)**: Replace `FormatToolbar`'s duplicate `Defaults` panel and scattered settings controls (`Theme`, `AppLock` settings, `DailyJournalReminder`, `SyncBackend`, `Backup`) with one 4-category `Settings` screen (`Appearance`, `Journal & Reminders`, `Security`, `Sync & Backup`).
3. **Always-Available `PropertiesDrawer` & Auto-Save Locking**: Surface `PropertiesDrawer` via a clear top-bar trigger (`Properties` button on Desktop `Ctrl+I`, dedicated top-bar icon button on Android) and keep `LockedNote` encryption available even on an unsaved scratch `Note` or empty `Journal` by persisting the `.md` file on demand first.

## Exact Deduplication Matrix
- **`FormatToolbar`**: Remove `Defaults` button and popup/bottom sheet on Desktop and Android. Keep `Memory` and `Raw .md` exclusively here.
- **`Journal` Header**: Remove duplicate `Add Memory` button (keep Mood, Favorite Star, Date/Today).
- **`PropertiesDrawer` / `NotePropertiesSheet`**: Remove duplicate `Markdown Source Mode` toggle (handled solely in `FormatToolbar`). Ensure `Encrypt & Lock Note` is always shown and persists unsaved items before encrypting.
- **Desktop Chrome & Panes**:
  - `WindowTitleBar`: Add labeled `Properties` toggle pill and Gear `Settings` button (`Ctrl+,`); remove standalone `Theme` toggle (moved into `Settings -> Appearance`).
  - `Sidebar`: Remove duplicate `All | Journals | Favs | Archive` filter pills, duplicate search bar, duplicate `+`, `App Lock`, and `Export Backup` buttons. Keep Folders, `FavoriteCategory`, `#Tags`, Colors, `Insights`/`Memories` quick launch, and `Trash`.
  - `NoteListPane`: Remove duplicate `Insights` chip. Owns `All | Journals | Favs | Archive` filter pills, Sort, Search, `ActivityHeatmap`, Cards, and `+ New`.
  - `MoodInsights`: Remove reminder toggle/hour config (moved to `Settings -> Journal & Reminders`).
- **Android Shell**:
  - `TopTabBar`: `[Menu] [Title/Subtitle] [OpenTabs N badge] [Properties icon] [+] [Gear Settings icon] [⋮ More (Save, Open .md, Export .md)]`.
  - `SidebarDrawer`: Remove duplicate `Journals`, `All Notes`, `Memories`, `Insights`, `App Lock`, and `Export Backup` items; focus strictly on Workspace card, Folders, `FavoriteCategory`, `#Tags`, `Trash`, and folder/note search.
  - `NoteListScreen`: Remove duplicate top `< Back`, `+`, and `Insights` header links; rely cleanly on `FolioBottomNavBar`/`Rail` and `ExtendedFloatingActionButton`.

## Vertical Slices (TDD)
- **Slice A**: Docs (`GLOSSARY.md` + `dedup-and-settings-slices.md`).
- **Slice B**: Desktop deduplication (`FormatToolbar`, `JournalView`, `PropertiesDrawer` auto-save lock, `Sidebar`, `NoteListPane`, `MoodInsights`, `WindowTitleBar`).
- **Slice C**: Desktop `SettingsModal` (`Ctrl+,`, Gear button, 4 categories: `Appearance`, `Journal`, `Security`, `Sync & Backup`).
- **Slice D**: Android deduplication (`RichFormatToolbar`, `NotePropertiesSheet` auto-save lock, `SidebarDrawer`, `NoteListScreen`, `MoodInsightsScreen`, `TopTabBar` with `Properties` + `Gear`).
- **Slice E**: Android categorized `SettingsModal` (`SettingsCategory` chips, all 4 categories) + full workspace verification & live screenshots.
