# Android Material 3 Expressive UI Specification (`folio-new-look`)

Architectural and visual specification for FOLIO's redesigned Android Jetpack Compose UI (`android/app/src/main/java/app/folio/notes/ui/`), grounded in **Material 3 Expressive (M3E)** guidelines and modern mobile journaling ergonomics (**Day One**, **Apple Journal**, **Material Design 3**).

All state and persistence remain backed cleanly by the existing `FolioViewModel` and `crates/folio-ffi` UniFFI bridge synced with `main` (zero breaking Rust FFI changes required).

---

## 1. Why Android Diverges from Desktop (`ADR 0012`)

1. **No Phone Top Tab Strip**: Replaces Desktop's chrome `TopTabBar` (`Journals | Untitled.md | ...`) with an M3 **Open Tabs Badge (`[2]`)** in `TopAppBar` opening a `ModalBottomSheet` switcher, freeing horizontal header space for titles, Sync pill, and Properties.
2. **No Bottom IDE `StatusBar`**: Removes `journals/2027-01-01.md | Ln 3, Col 1 | 4w · LF | Local` from the bottom of the phone viewport; moves word count / dirty / sync indicator cleanly into TopAppBar subtitle & `NotePropertiesBottomSheet`.
3. **Adaptive `PrimaryDestination` Navigation**: Adds a clean 4-destination Material 3 **`NavigationBar`** (`80.dp` height, pill indicator) on compact phones (`< 600dp` width) — **`Journal`**, **`Notes`**, **`Memories`**, **`Insights`** — automatically switching to an M3 **`NavigationRail`** on tablets/foldables (`>= 600dp`).
4. **Touch-First Expressive Pickers**: Replaces cramped `15px`/font dropdown popups with a keyboard-docked **`FloatingFormatBar`** (`imePadding()`) opening large **`28.dp` `ModalBottomSheet` pickers** (`48.dp` minimum touch targets throughout).

---

## 2. Screen Topology & Portrait/Tablet Wireframes

### 2.1 Compact Phone (`< 600dp`) — `Journal` Destination

```text
+------------------------------------------+
| [≡]  Journal             [2] [☁✓] [✨] [⋮]|  <- 64dp M3 TopAppBar (subtitle: "Synced · 142w")
+------------------------------------------+
|  <   Sun   Mon   Tue   Wed   Thu  [Fri]  |  <- Weekly Sun..Sat pill strip (tonal card)
|      27    28    29    30    31   [ 1 ]  |
|------------------------------------------|
|  Jan 1, 2027  [Today]             [★] [ℹ] |  <- Expressive Hero Header + Weather/Loc chips
|  ┌────────────────────────────────────┐  |
|  │ Mood    [😞] [😕] [😐] [🙂] [🤩]   │  |  <- Tonal container pill; spring pop on tap
|  └────────────────────────────────────┘  |
|                                          |
|  # Morning Reflections                   |  <- Spacious Editorial Live Block Canvas
|  Warm daylight coming through...         |     (16.dp horizontal padding, 1.6 line height,
|  ┌────────────────────────────────────┐  |      rounded 16.dp Memory photo cards)
|  │        [ Memory Photo Card ]       │  |
|  └────────────────────────────────────┘  |
|                                          |
|  ╔════════════════════════════════════╗  |  <- Keyboard-docked FloatingFormatBar (when editing)
|  ║ [Georgia▾] [20px▾] [B][I][U] [🎨] [≡]║  |     (`CircleShape`, tonalElevation = 6.dp)
|  ╚════════════════════════════════════╝  |
+------------------------------------------+
| [📅 Journal]  [📄 Notes]  [🖼 Memories]  [📊 Insights] |  <- 80dp M3 NavigationBar (hidden while IME up)
+------------------------------------------+
```

### 2.2 Compact Phone — `Notes` Destination (`NoteListScreen` + `ActivityHeatmap`)

```text
+------------------------------------------+
| [≡]  All Notes            [🔍] [↑↓] [+]   |  <- Search expands inline AnimatedVisibility bar
+------------------------------------------+
| [All] [Journals] [Favorites] [Archive]   |  <- FilterChip horizontal carousel (`8.dp` gap)
|                                          |
| ┌─ Activity & Mood (Jan 2027) ─────────┐ |  <- Collapsible M3 Filled Card (`16.dp` radius)
| │  7-col heatmap tiles + Streak chip   │ |
| └──────────────────────────────────────┘ |
|                                          |
| PINNED                                   |
| ┌──────────────────────────────────────┐ |  <- `20.dp` radius Card (`surfaceContainerLow`)
| │┃ Roadmap 2027                   📌🔒  │ |     Swipe right -> Archive; Swipe left -> Trash
| │┃ Updated design tokens & sync...     │ |
| │┃ 2h ago   #ui  #design              │ |
| └──────────────────────────────────────┘ |
|                 (+) New Note ExtendedFAB |
+------------------------------------------+
| [📅 Journal]  [📄 Notes]  [🖼 Memories]  [📊 Insights] |
+------------------------------------------+
```

---

## 3. Dependency & Theme Strategy (`Theme.kt` & `build.gradle.kts`)

### 3.1 Compose BOM & Material 3 Expressive Alignment

- **Current Offline Safe Baseline** (`compose-bom:2024.12.01`, `material3 ~1.3.1`):
  - Wrap root app in `FolioMaterialTheme` using the full M3 tonal hierarchy (`surfaceContainerLowest`..`surfaceContainerHighest`) matching Table 1.1 of [UI Guide](ui-guide.md) (`#FAF9F6` Warm Paper light / `#131418` Obsidian Slate dark).
  - Define an explicit `FolioMotion` object exposing M3 Expressive spring specs via standard `androidx.compose.animation.core.spring(...)` so every transition runs identically offline today:
    - `FastSpatial`: `spring(dampingRatio = 0.6f, stiffness = 800f)`
    - `DefaultSpatial`: `spring(dampingRatio = 0.8f, stiffness = 380f)`
    - `SlowSpatial`: `spring(dampingRatio = 0.8f, stiffness = 200f)`
    - `FastEffects`: `tween(durationMillis = 150, easing = FastOutSlowInEasing)`
- **Online Upgrade Path (`compose-bom: 2025.12+` / `material3: 1.5.0`)**:
  - Wrap root in `MaterialExpressiveTheme(motionScheme = MotionScheme.expressive(), colorScheme = ..., typography = ..., shapes = FolioShapes)` and swap `FloatingFormatBar`'s custom tonal `Surface` directly to native `HorizontalFloatingToolbar` (`@OptIn(ExperimentalMaterial3ExpressiveApi::class)`).

### 3.2 `FolioShapes` Token Scale

| Shape Token | Radius / Style | Usage |
| --- | --- | --- |
| `Shape.Small` | `10.dp` | Filter chips, mood emoji pills, inline code blocks, heatmap day tiles |
| `Shape.Medium` | `16.dp` | Note cards, journal mood bar, `Memory` photo containers, FAB, callout cards |
| `Shape.Large` | `24.dp` | Floating toolbar pill (`CircleShape` / `28.dp`), dialog cards, insight hero cards |
| `Shape.Sheet` | `RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)` | All `ModalBottomSheet` surfaces (Properties, Formatting Pickers, Open Tabs Switcher, Favorites Picker) |

---

## 4. Component-by-Component Element Metadata

Every interactive element enforces a minimum **`48.dp × 48.dp` touch target** (`Modifier.defaultMinSize(48.dp)`) and Material 3 tonal hierarchy:

### 4.1 Chrome, Navigation & Switchers

| Component & File | Dimensions & Spacing | M3 Surface / Color Tokens | Icon & Typography | Motion & Interactions |
| --- | --- | --- | --- | --- |
| **`FolioTopAppBar`** (`TopTabBar.kt` -> `FolioTopBar.kt`) | `h: 64.dp`, `px: 8.dp`, `statusBarsPadding()` | `surface` -> `surfaceContainer` on scroll (`TopAppBarDefaults.pinnedScrollBehavior()`) | `Icons.Rounded.Menu` (`24.dp`), Title `titleMedium` (`18.sp SemiBold`), Subtitle `labelSmall` (`11.sp`, Sync dot + word count), Open Tabs counter chip (`28.dp` circle pill `secondaryContainer`), Sync status icon (`CloudDone`/`Sync` spinning/`CloudOff`), Overflow `MoreVert` | Subtitle transitions via `AnimatedContent`; tapping Tabs badge opens `OpenTabsSheet`; tapping Sync triggers sync/opens `SyncModal` |
| **`FolioNavigationBar` / `Rail`** (`MainActivity.kt` / `NavigationChrome.kt`) | Phone: `NavigationBar` `h: 80.dp`, `navigationBarsPadding()`, auto-hides (`AnimatedVisibility` slide+fade) when software keyboard (IME) is open! Tablet `>= 600dp`: `NavigationRail` (`w: 80.dp`) | `surfaceContainerLow`; active pill `primaryContainer` / `onPrimaryContainer` (`#5B9DF924` dark, `#2563EB1A` light) | `CalendarToday`, `Description`, `PhotoLibrary`, `Insights`; label `labelMedium` (`12.sp SemiBold`) | `AnimatedContent` crossfade + horizontal slide across 4 primary destinations (`Journals`, `Notes`, `Memories`, `Insights`); `DrawerLayout` swipe remains available |
| **`SidebarDrawerContent`** (`SidebarDrawer.kt`) | `ModalDrawerSheet` `w: 312.dp` (`max 82%` screen), `28.dp` right corners | `surfaceContainerLow`; section cards `surfaceContainer` (`16.dp` radius) | Custom workspace header (`FOLIO` icon `28.dp`, `@username`, Sync badge); search pill `h: 48.dp`; `Favorites`, `Folders`, `Tags`, `ColorLabels`, `Archive`, `Trash` rows `h: 48.dp` (`12.dp` pill highlight on active) | Swipe-to-open/close with predictive back; inline folder/category creation uses `OutlinedTextField` inside drawer card |
| **`OpenTabsBottomSheet`** (replaces phone top tab bar!) | `ModalBottomSheet` (`28.dp` top corners, `px: 16.dp`, `pb: 24.dp`) | `surfaceContainerLow`; active tab card `primaryContainer` (`16.dp` radius) | Lists all open scratch & file `Tab`s + pinned `Daily Journal` shortcut + `New Scratch Note` primary button (`h: 48.dp`) + `Open File (SAF)` secondary button | Swipe card horizontally or tap `Close` icon to close (`triggers Save/Discard dialog if dirty`) |

### 4.2 `JournalPane` & `EditorialCanvas`

| Component & File | Dimensions & Spacing | M3 Surface / Color Tokens | Icon & Typography | Motion & Interactions |
| --- | --- | --- | --- | --- |
| **`WeeklyDateStrip`** (`JournalPane.kt`) | `px: 12.dp`, `py: 8.dp`, 7 equal-weight columns (`weight(1f)`) + `40.dp` chevron arrows | Selected pill: `primary` fill (`onPrimary` text), Today unselected: `1.5.dp` `primary` border; entry indicator `5.dp` dot | Day name `labelSmall` (`11.sp`), Date num `titleMedium` (`16.sp Bold`) | Preserves FOLIO's `Sun..Sat` strip; horizontal fling/tap updates date; color/scale animates with `FastSpatial` spring |
| **`JournalHeroHeader`** (`JournalPane.kt`) | `px: 16.dp`, `pt: 8.dp`, `pb: 12.dp` | `Today` tonal badge (`primaryContainer`), `Favorite` star toggle chip (`h: 36.dp`), Weather/Location assist chips (`AssistChip`) | Date `headlineMedium` (`24.sp Bold`, `-0.02em`), chips `labelMedium` | Tapping `Today` snaps back to current date; `Favorite` opens `28.dp` `ModalBottomSheet` category selector |
| **`MoodSelectorCard`** (`JournalPane.kt`) | `mx: 16.dp`, `h: 56.dp`, `px: 14.dp`, `radius: 16.dp` | `surfaceContainerLow`; selected emoji circle `42.dp` fills Mood level tint (`Table 1.4` of UI Guide) + `1.5.dp` border | `"Mood"` label `labelLarge` + 5 emoji buttons (`22.sp`, `44.dp` touch box) | `animateFloatAsState` spring scale (`1.0f -> 1.18f` on active mood with `FastSpatial` spring `0.6f / 800f`) |
| **`LiveMarkdownEditor`** (`LiveMarkdownEditor.kt`) | `px: 16.dp`, `pb: 96.dp` (room for floating toolbar / FAB); paragraph spacing `8.dp` | Transparent over `bg.canvas`; Callouts & Code blocks rendered as `12.dp` tonal `Surface`s (`bg.code_block`, `3.dp` left bar); `Memory` photos `16.dp` rounded `Card` with top-right `Close` icon pill (`28.dp` inside `48.dp` tap zone) & bottom drag/resize bar | Typography from active `FolioFontFamily` / `editorFontSize` (`15.sp–16.sp`, `1.55` line height); H1 `24.sp Bold`, H2 `20.sp SemiBold` | Interactive checklists toggle via `toggleChecklistAt`; tapping `Memory` card opens `28.dp` `MemorySettingsBottomSheet` (Width slider `20..100%`, Alignment Left/Center/Right, Wrap Square/TopBottom) |
| **`FloatingFormatBar` + Picker Sheets** (`RichFormatToolbar.kt`) | Floats above keyboard (`imePadding().padding(horizontal = 12.dp, vertical = 8.dp)`), `h: 52.dp`, `shape: CircleShape` (`26.dp`), scrollable inner row | `surfaceContainerHigh`, `tonalElevation = 6.dp`, subtle `1.dp border.subtle`; active toggle fills `primaryContainer` | `Font` pill (`Font: Georgia ▾`), `Size` pill (`20px ▾`), `B`, `I`, `U`, `TextColor` dot, `Highlight` dot, `Clear`, `AddPhotoAlternate`, `Code` (`Raw .md`) | Tapping Font/Size/Color/Highlight opens a touch-friendly **`28.dp` `ModalBottomSheet`** (searchable Font grid, 10–48px size slider + quick chips, 16-swatch Color circle grid `44.dp` circles, plus an **"Editor Defaults"** tab inside the sheet!) |

### 4.3 `NoteListScreen`, `MemoryGallery`, `MoodInsights` & `PropertiesSheet`

| Screen / Component | Visual & Structural Upgrades | Motion & Interactions |
| --- | --- | --- |
| **`NoteListScreen`** (`NoteListScreen.kt`) | `FilledCard` / `Surface` cards (`surfaceContainerLow`, `20.dp` corner radius, `12.dp` spacing, `4.dp` left `ColorLabel` strip); collapsible `ActivityHeatmapCard` (`16.dp` radius); `AnimatedVisibility` search bar; Extended FAB (`New Note`) hiding on downward scroll | `SwipeToDismissBox` on note cards (Swipe Right -> Archive with green container; Swipe Left -> Move to Trash with red container + Snackbar Undo); card tap navigates into Editor (`SharedTransitionLayout` container transform when available) |
| **`MemoryGalleryScreen`** (`InsightsGalleryDialogs.kt`) | Edge-to-edge 2-col / 3-col adaptive `LazyVerticalGrid` (`12.dp` gaps, `16.dp` rounded corners, subtle bottom gradient scrim with date pill `Jan 1`); tapping photo opens full-screen dark Lightbox (`black` scrim, pinch-to-zoom, bottom action sheet `"Open Parent Note"`) | `AnimatedContent` grid-to-lightbox transition + swipe-down to dismiss Lightbox |
| **`MoodInsightsScreen`** (`InsightsGalleryDialogs.kt`) | Elevated hero cards (`24.dp` radius) for **Current Streak**, **Average Mood**, and **Period Selector (`SegmentedButton` 7d / 30d / All)**, animated `animateFloatAsState` horizontal distribution bars colored via `Table 1.4` mood palette, plus Daily Journal Habit `Switch` & time picker card | Bars animate smoothly from `0f -> targetFraction` with `DefaultSpatial` spring when switching period |
| **`NotePropertiesBottomSheet`** (`NotePropertiesSheet.kt`) | Full-height draggable `ModalBottomSheet` (`28.dp` top radius); top segmented quick actions (`Pin`, `Archive`, `Lock`, `Trash` in `48.dp` M3 tonal buttons), 8-swatch `ColorLabel` row (`36.dp` circles), `#Tag` `InputChip` flow, `Reminder` scheduler sheet, `[[Backlink]]` list, `NoteHistory` `DiffViewer` (`diff.added_bg`/`diff.removed_bg`), and `Export (.md / .html / .zip)` | Smooth `animateContentSize(DefaultSpatial)` when expanding diff hunks inside `NoteHistory` |
| **`AppLockScreen` & Modals** (`SecurityOverlays.kt`, `Modals.kt`) | `AppLockScreen`: clean centered lock shield + 6-dot animated PIN indicator (`shake` keyframe on error) + elevated circular keypad (`68.dp` buttons) + prominent `Unlock with Biometrics` tonal button (`FLAG_SECURE` enforced when enabled); Sync / Vault / Conflict dialogs upgraded to `24.dp` M3 dialogs/sheets with clear status chips | Shake animation on wrong PIN; biometric prompt auto-triggers cleanly on resume |

---

## 5. Android Animation Choreography Summary

| Interaction | Compose API | Motion Config | Reduced-Motion Behavior |
| --- | --- | --- | --- |
| Destination switches (`Journal`/`Notes`/`Memories`/`Insights`) | `AnimatedContent` | `fadeIn(180ms)` + subtle `slideInHorizontally` (`SlowSpatial`) | Instant crossfade (`fadeIn(1ms)`) |
| `FloatingFormatBar` / `NavigationBar` IME swap | `AnimatedVisibility` | `slideInVertically` + `fadeIn` (`DefaultSpatial` `0.8f / 380f`) | Instant show/hide |
| `Mood` button selection | `animateFloatAsState` + `animateColorAsState` | Scale `1.0f <-> 1.18f` (`FastSpatial` `0.6f / 800f`) | Color change only (`scale = 1.0f`) |
| `SwipeToDismissBox` Archive/Trash | Material 3 `rememberSwipeToDismissBoxState` | Native M3 positional threshold `0.35f` | Same functional swipe without spring overshoot |
| `ActivityHeatmap` & `MoodInsights` bar fill | `animateFloatAsState` | `0f -> fraction` (`DefaultSpatial`) | Direct `fraction` value |
| Modal & Picker Sheets | Material 3 `ModalBottomSheet` | Native M3 predictive-back sheet physics (`28.dp` top corners) | System default |
| Sync progress icon | `rememberInfiniteTransition` | Linear `360°` over `1000ms` while `SyncStatus.Syncing` | Static icon |
