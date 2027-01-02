# `folio-new-look` Vertical Implementation Slices Roadmap

Incremental delivery plan implementing [Desktop UI Spec](../blueprints/desktop-ui-spec.md) and [Android UI Spec](../blueprints/android-ui-spec.md) over the unified design tokens in [UI Guide](../blueprints/ui-guide.md) and [ADR 0012](../adr/0012-platform-native-desktop-and-android-ui-shells.md).

**Hard Guardrail**: `crates/folio-core` and `crates/folio-ffi` remain synced with `main`. Zero breaking schema, FFI, Git sync, or storage changes are introduced by UI slices.

---

## Slice Overview

| Slice | Theme | Primary Target(s) | Key Deliverable |
| --- | --- | --- | --- |
| **1** | Foundation: Color Tokens, Lucide SVGs & Motion Primitives | Desktop + Android | Upgraded `Theme` / `FolioPalette` tonal tokens, `assets/icons/*.svg` + `src/ui/icons.rs`, `FolioMotion` + `FolioShapes` |
| **2** | Desktop Chrome, Spring Panes & Status Slim-Down | Desktop (`src/ui/`) | `40px` `WindowTitleBar`, crisp pill tabs with SVG icons, `with_spring` collapsible `Sidebar` & `NoteListPane`, slim bottom status bar |
| **3** | Desktop Editorial Canvas, Journal Strip & Floating/Sleek Toolbar | Desktop (`src/ui/`) | Centered `740px` editorial canvas, upgraded `Sun..Sat` + 5-mood spring pop + Weather/Location chips, refined `FormatToolbar` & `Memory` cards |
| **4** | Desktop `CommandPalette` (`Ctrl+K`), `ZenMode` & Responsive Overlays | Desktop (`src/ui/`) | Fuzzy `CommandPalette`, `ZenMode` (`Ctrl+Shift+Z`), `<1280px` / `<920px` auto-collapse, redesigned `PropertiesDrawer`, `DiffViewer`, `MemoryGallery`, `MoodInsights` |
| **5** | Android Expressive Navigation Shell (`NavigationBar`/`Rail` + `OpenTabsSheet`) | Android (`android/`) | Removes desktop `TopTabBar` & bottom `Ln/Col/CRLF` `StatusBar`; adds 4-destination `NavigationBar`/`Rail`, M3 `FolioTopAppBar`, `OpenTabsBottomSheet`, `AnimatedContent` transitions |
| **6** | Android Keyboard-Docked `FloatingFormatBar` & `28dp` Picker Sheets | Android (`android/`) | Touch-first `FloatingFormatBar` above IME (`CircleShape`, `6.dp` tonal elevation) + `28.dp` `ModalBottomSheet` Font/Size/Color/Highlight pickers + updated `JournalPane` spring Mood bar |
| **7** | Android Cards, Swipe Actions, Galleries & Security Polish | Android (`android/`) | `20.dp` `NoteListScreen` cards with `SwipeToDismissBox` Archive/Trash + Undo Snackbar, full-screen `MemoryGallery` Lightbox, `MoodInsights` animated bars, `NotePropertiesBottomSheet`, `AppLock` shake keypad |
| **8** | Accessibility, Motion Parity & Cross-Device E2E Showcase | Desktop + Android | `reduce_motion` / Android Animator Scale verification, full Desktop Win32 & Android emulator visual walkthrough, sync regression test against `main` backend |

---

## Detailed Vertical Slice Definitions

### Slice 1 — Design Foundation: Tonal Tokens, Lucide Vector Icons & Motion Primitives
- **Scope**:
  - **Desktop**:
    - Update [src/app/theme.rs](file:///c:/Users/hey1d/OneDrive/Desktop/PREPARE/github%20fun/notepad/src/app/theme.rs) with Obsidian Slate (`#131418` / `#191B20` / `#1D1F26`) dark and Warm Paper (`#FAF9F6` / `#F2F1ED` / `#FFFFFF`) light tokens (`bg_card`, `bg_elevated`, `bg_scrim`, `accent_soft`, `status_success`, `status_warning`, `diff_added_bg`, `diff_removed_bg`, semantic mood/color tints).
    - Add 34 Lucide 24×24 `1.65px`-stroke SVGs into `assets/icons/*.svg` and implement `src/ui/icons.rs` (`FolioIcon` enum wrapping `gpui::svg().data(include_bytes!(...))`).
    - Update [src/ui/primitives/mod.rs](file:///c:/Users/hey1d/OneDrive/Desktop/PREPARE/github%20fun/notepad/src/ui/primitives/mod.rs) with `FolioSprings` presets (`SNAPPY`, `PANE`, `POPOVER`) and modern button/badge/toast primitives.
  - **Android**:
    - Update [Theme.kt](file:///c:/Users/hey1d/OneDrive/Desktop/PREPARE/github%20fun/notepad/android/app/src/main/java/app/folio/notes/ui/theme/Theme.kt) with complete M3 `surfaceContainerLowest..Highest` mapping from UI Guide Table 1.1, `FolioShapes` (`10/16/24/28.dp`), `FolioMotion` (`FastSpatial`, `DefaultSpatial`, `SlowSpatial`), and semantic `Mood`/`ColorLabel` color helpers.
- **Verification**:
  - `cargo test --offline --workspace --locked` + `cargo clippy --offline --workspace --all-targets -- -D warnings` pass.
  - Unit tests verify hex contrast pairs & `FolioIcon` non-empty SVG bytes for every enum variant; Android `assembleDebug` + unit tests pass.

### Slice 2 — Desktop Navigation Chrome, Spring Sidebars & Card Redesign
- **Scope**:
  - **Desktop**:
    - Rebuild `src/ui/tab_bar.rs` into the `40px` `WindowTitleBar` with `FolioIcon` glyphs, pill-style tabs, `Ctrl+K` trigger pill, and animated `Sync` spinner (`Transformation::rotate`).
    - Refactor `src/ui/sidebar.rs` to use `with_spring` (`FolioSprings::PANE`) instead of manual `Instant` polling, add crisp SVG icons per section/folder/tag, and upgrade count badges.
    - Refactor `src/ui/note_list_pane.rs` (`ActivityHeatmap` 18px rounded tiles + `NoteCard` tonal cards with 3px `ColorLabel` strip and up to 2 tag chips) and `src/ui/status_bar.rs` (compact `26px` breadcrumb/status bar).
- **Verification**:
  - Launch `folio.exe` on Windows, inspect screenshots confirming zero ASCII chrome glyphs, smooth sidebar/list open/close, and crisp active/hover card contrast in Dark & Light themes.

### Slice 3 — Desktop Centered Editorial Canvas, Journal Strip & FormatToolbar
- **Scope**:
  - **Desktop**:
    - Wrap `src/ui/journal_view.rs` & `src/ui/editor_view.rs` Live View in a centered `max_w(px(740.0))` editorial container with `32px` side padding, modern blockquote left bars, code block Copy pill, and `JournalHeroHeader` (`24px Bold` date, `Today` pill, Weather/Location chips, spring-popped 5-mood bar, clean `Create Daily Journal` empty card).
    - Modernize `src/ui/format_toolbar.rs` (grouped segmented pill styling, SVG icons, `anchored()`/`with_animation` popovers) and `Memory` image cards (`12px` radius, SVG `x.svg` close pill, subtle resize edge cues).
- **Verification**:
  - Visual screenshot inspection of empty Journal, active Journal with `Memory` wrap + inline rich runs (`Georgia`, `24px`, `Bold`), and checklist toggling + Undo.

### Slice 4 — Desktop `CommandPalette` (`Ctrl+K`), `ZenMode` & Redesigned Inspector/Modals
- **Scope**:
  - **Desktop**:
    - Add `src/ui/command_palette.rs` (`Ctrl+K` / titlebar trigger, fuzzy matching Notes, `#Tags`, Journal dates, and `AppAction` commands with arrow-key + Enter selection and `160ms` scale/fade enter animation).
    - Add `ToggleZenMode` (`Ctrl+Shift+Z`) in `src/app/actions.rs` + `src/app/keymap.rs` + `src/ui/window.rs`, plus responsive breakpoint auto-collapse rules (`>=1280px` / `920..1279px` / `<920px`).
    - Restyle `src/ui/properties_drawer.rs` (card-grouped sections, 22px circular swatch rings, green/red `DiffViewer`), `src/ui/insights_gallery.rs` (`MemoryGallery` grid + zoom Lightbox + `MoodInsightsModal`), `src/ui/security_modals.rs`, and `src/ui/sync_modal.rs`.
- **Verification**:
  - Keyboard-drive `Ctrl+K` -> jump to note -> `Ctrl+Shift+Z` ZenMode -> `Ctrl+I` PropertiesDrawer -> `DiffViewer` restore; confirm zero regressions across `cargo test --offline --workspace --locked`.

### Slice 5 — Android Material 3 Expressive Shell (`NavigationBar`/`Rail` + `OpenTabsBottomSheet`)
- **Scope**:
  - **Android**:
    - Update [MainActivity.kt](file:///c:/Users/hey1d/OneDrive/Desktop/PREPARE/github%20fun/notepad/android/app/src/main/java/app/folio/notes/MainActivity.kt), `TopTabBar.kt` -> `FolioTopBar.kt`, and remove bottom `StatusBar` chrome from the phone scaffold (relocating word count + sync badge into TopAppBar subtitle).
    - Implement 4-destination adaptive `FolioNavigationBar` (`Journals`, `Notes`, `Memories`, `Insights`) + `NavigationRail` (`>= 600dp` width) with `AnimatedContent` transitions and IME-aware auto-hide.
    - Add `OpenTabsBottomSheet` (`ModalBottomSheet` with `28.dp` top corners) triggered from the TopAppBar `[N]` badge so multi-tab scratch/file notes work seamlessly without crowding the top bar, plus upgraded `SidebarDrawer.kt` (`312.dp` drawer with tonal section cards).
- **Verification**:
  - Android unit tests + `assembleDebug` pass; install on `emulator-5554` and verify `android layout` shows M3 `NavigationBar`, `FolioTopAppBar` with tab counter badge, `OpenTabsBottomSheet`, and zero `Ln/Col/CRLF` bottom bar.

### Slice 6 — Android Keyboard-Docked `FloatingFormatBar` & `28dp` Picker Sheets
- **Scope**:
  - **Android**:
    - Redesign `RichFormatToolbar.kt` into `FloatingFormatBar` (`CircleShape`, `tonalElevation = 6.dp`, `imePadding()`) and move Font search/grid, Font Size slider + quick chips, Text Color 16-swatch circles, Highlight 12-swatch circles, and Editor Defaults into a touch-friendly `28.dp` `ModalBottomSheet`.
    - Upgrade `JournalPane.kt` (`Sun..Sat` expressive pill strip, `JournalHeroHeader`, `MoodSelectorCard` with `FastSpatial` scale spring bounce, and `Memory` card styling in `LiveMarkdownEditor.kt` with `MemorySettingsBottomSheet`).
- **Verification**:
  - Live emulator test: tap Font picker sheet -> select Georgia + 20px -> tap notepad -> type across Enter -> verify keyboard-docked `FloatingFormatBar` replaces bottom `NavigationBar` cleanly without obscuring typed lines.

### Slice 7 — Android Rich Feed Cards, Swipe Actions, Galleries, Properties & Lock Polish
- **Scope**:
  - **Android**:
    - Redesign `NoteListScreen.kt` (`20.dp` `FilledCard` items, `4.dp` `ColorLabel` stripe, collapsible `ActivityHeatmapCard`, `SwipeToDismissBox` Right -> Archive / Left -> Trash with Undo Snackbar, scrolling ExtendedFAB).
    - Promote `MemoryGalleryScreen` & `MoodInsightsScreen` from dialogs (`InsightsGalleryDialogs.kt`) into full-screen bottom-nav destinations (with pinch-zoom Lightbox + animated distribution bars).
    - Upgrade `NotePropertiesSheet.kt` (`28.dp` sheet, `48.dp` quick toggles, expandable `DiffViewer`), `SecurityOverlays.kt` (`AppLock` error shake + biometric prompt), and `Modals.kt`.
- **Verification**:
  - Run `./gradlew testDebugUnitTest assembleDebug`; verify full end-to-end flows on `emulator-5554` (swipe card -> Undo, Memories lightbox -> Open Parent Note, Insights 7d/30d switch, AppLock PIN + Properties diff restore).

### Slice 8 — Reduced-Motion Audit, Regression & Live Cross-Platform Parity Check
- **Scope**:
  - Verify `App::reduce_motion` (Desktop) and system `AnimatorDurationScale = 0` (Android) snap cleanly without broken states.
  - Run headless multi-device sync tests (`folio-core` `sync_workflows`, `note_workflows`, `journal_workflows`) verifying full compatibility with `main`.
  - Capture updated Desktop + Android showcase screenshots into `docs/` or review artifact.
- **Verification**:
  - Full `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, Android `testDebugUnitTest`, and live Desktop + Android visual review pass cleanly.
