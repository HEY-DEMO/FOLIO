# FOLIO Visual Design Language, Tokens, Iconography & Motion (`folio-new-look`)

Unified design reference for FOLIO's redesigned **Desktop (`gpui`)** and **Android (Jetpack Compose Material 3 Expressive)** shells over the shared Rust backend (`crates/folio-core` + `crates/folio-ffi`).

While both apps preserve FOLIO's recognizable identity (the warm weekly `Sun..Sat` journal strip, 5-stage `Mood` rating, and file-first `.md` workflows), they intentionally diverge at the UI layer per [ADR 0012](../adr/0012-platform-native-desktop-and-android-ui-shells.md):
- **Desktop (`desktop-ui-spec.md`)** follows modern desktop craft tools (**Craft**, **Bear 2**, **Linear**, **Zed**): layered dark/warm-paper tonal surfaces instead of harsh box grids, `720px` centered editorial reading column, Lucide vector SVG icons (`gpui::svg()`), `Ctrl+K` `CommandPalette`, and velocity-preserving `gpui::with_spring` panel physics.
- **Android (`android-ui-spec.md`)** follows **Material 3 Expressive** (**M3E**) and mobile-first journaling (**Day One**, **Apple Journal**): edge-to-edge layout, adaptive `NavigationBar` / `NavigationRail`, floating keyboard-anchored formatting pill (`HorizontalFloatingToolbar`), `28.dp` `ModalBottomSheet` pickers, and spring physics (`MotionScheme.expressive()`).

Detailed platform layouts live in:
- [Desktop UI Specification](desktop-ui-spec.md)
- [Android UI Specification](android-ui-spec.md)
- [Vertical Implementation Slices](../plans/folio-new-look-slices.md)

---

## 1. Visual North Star & Palette Philosophy

Avoid harsh `#000000` / `#FFFFFF` extremes. Depth comes from **tonal surface steps** (`bg_chrome -> bg_list_pane -> bg_canvas -> bg_card -> bg_elevated`) rather than heavy `1px` grid lines around every widget. Hairline dividers stay translucent (`border_hairline` / `border_subtle`) and only demarcate structural pane boundaries.

### 1.1 Core Surface, Text & Brand Tokens

| Semantic Token | Dark Theme (`Obsidian Slate`) | Light Theme (`Warm Paper`) | Contrast & Role |
| --- | --- | --- | --- |
| `bg.canvas` | `#131418` | `#FAF9F6` | Primary writing & reading canvas (warm alabaster in light; deep slate in dark) |
| `bg.chrome` | `#191B20` | `#F2F1ED` | Left `Sidebar`, titlebar, bottom bar, drawer shell |
| `bg.list_pane` | `#16171C` | `#F6F5F1` | Middle `NoteListPane` subtle step between `Sidebar` and `Canvas` |
| `bg.card` | `#1D1F26` | `#FFFFFF` | Note cards, journal mood bar, callout surfaces, heatmap card |
| `bg.card_selected` | `#252834` | `#FFFFFF` | Active card with `1.5px` accent ring or subtle elevation |
| `bg.elevated` | `#22252E` | `#FFFFFF` | Popovers, dropdowns, `CommandPalette`, `ModalBottomSheet` |
| `bg.hover` | `#232630` | `#EAE8E2` | Row/icon hover tint (subtle +4% lightness step) |
| `bg.active_line` | `#1B1D24` | `#F2F4F8` | Active cursor line highlight in Raw `.md` / focused block |
| `bg.code_block` | `#181A21` | `#F1EFEA` | Fenced code blocks inside Live & Raw views |
| `bg.selection` | `#3B82F64D` | `#2563EB33` | Editor text selection tint |
| `bg.scrim` | `#090A0EA8` | `#14151A66` | Backdrop scrim behind modals / `CommandPalette` / overlays |
| `border.hairline` | `#292C36` | `#E5E3DC` | Subtle 1px structural divider between panes |
| `border.subtle` | `#22252E` | `#EEECE6` | Inner card outline and input idle border |
| `text.primary` | `#ECEEF4` | `#18191D` | Headings, active prose, primary labels (`>= 12:1` contrast) |
| `text.secondary` | `#9CA2B2` | `#5B606E` | Snippets, timestamps, secondary toolbar labels (`>= 5.2:1`) |
| `text.muted` | `#636978` | `#9297A4` | Placeholders, disabled labels, line numbers, raw markers |
| `accent.primary` | `#5B9DF9` | `#2563EB` | Active tab indicator, CTA buttons, focus ring, selected day pill |
| `accent.soft` | `#5B9DF924` | `#2563EB1A` | Active pill container fill, tag chip background |
| `accent.on_primary` | `#0B1324` | `#FFFFFF` | Foreground icon/text inside solid `accent.primary` button/pill |

### 1.2 Semantic Status & GitHub Sync Tokens

| Token | Dark Hex | Light Hex | Usage |
| --- | --- | --- | --- |
| `status.success` | `#34D399` | `#059669` | Synced checkmark, Vault unlocked, diff additions |
| `status.warning` | `#FBBF24` | `#D97706` | Offline queued sync, pending local edits, reminder due |
| `status.error` | `#F87171` | `#DC2626` | Sync error/conflict, delete forever, invalid PIN |
| `diff.added_bg` | `#10B98126` | `#0596691F` | `NoteHistory` `DiffViewer` added line fill |
| `diff.removed_bg` | `#EF444426` | `#DC26261F` | `NoteHistory` `DiffViewer` removed line fill |

### 1.3 `ColorLabel` 8-Color Metadata Matrix

Used for `NoteCard` 3px accent strip, `Sidebar` color filters, `PropertiesDrawer` swatch selector, and Android tonal dots:

| Color Name | Core Accent (`Dark / Light`) | Soft Chip Fill (`Dark / Light`) |
| --- | --- | --- |
| `Red` | `#F87171` / `#DC2626` | `#F8717122` / `#FEE2E2` |
| `Orange` | `#FB923C` / `#EA580C` | `#FB923C22` / `#FFEDD5` |
| `Yellow` | `#FACC15` / `#CA8A04` | `#FACC1522` / `#FEF9C3` |
| `Green` | `#4ADE80` / `#16A34A` | `#4ADE8022` / `#DCFCE7` |
| `Blue` | `#60A5FA` / `#2563EB` | `#60A5FA22` / `#DBEAFE` |
| `Purple` | `#C084FC` / `#9333EA` | `#C084FC22` / `#F3E8FF` |
| `Pink` | `#F472B6` / `#DB2777` | `#F472B622` / `#FCE7F3` |
| `Gray` | `#94A3B8` / `#64748B` | `#94A3B822` / `#F1F5F9` |

### 1.4 5-Level `Mood` Scale & `ActivityHeatmap` Tokens

| Mood Rating | Label | Emoji (Data Value) | Pill Fill (Dark / Light) | Heatmap Tile Tint |
| --- | --- | --- | --- | --- |
| `1` | Rough | `😞` | `#EF444426` / `#FEE2E2` | `#EF4444B8` |
| `2` | Low | `😕` | `#F9731626` / `#FFEDD5` | `#F97316B8` |
| `3` | Okay | `😐` | `#EAB30826` / `#FEF3C7` | `#EAB308B8` |
| `4` | Good | `🙂` | `#22C55E26` / `#DCFCE7` | `#22C55EC4` |
| `5` | Great | `🤩` | `#3B82F626` / `#DBEAFE` | `#3B82F6CC` |
| `None` | Active Note (no mood) | — | `accent.soft` | `accent.primary` (`0.45`–`0.85` alpha by word volume) |

### 1.5 Markdown Syntax Palette (`Raw .md` Mode & Inline Accents)

| Syntax Token | Dark Hex | Light Hex |
| --- | --- | --- |
| `syntax.plain` | `#ECEEF4` | `#18191D` |
| `syntax.punctuation` | `#5E6474` | `#9AA0AE` |
| `syntax.heading` | `#C4B5FD` | `#6D28D9` |
| `syntax.emphasis` | `#FCD34D` | `#B45309` |
| `syntax.inline_code_fg` | `#5EEAD4` | `#0F766E` |
| `syntax.inline_code_bg` | `#202731` | `#E6F3F0` |
| `syntax.blockquote` | `#94A3B8` | `#475569` |
| `syntax.list_marker` | `#5B9DF9` | `#2563EB` |
| `syntax.link_label` | `#60A5FA` | `#2563EB` |
| `syntax.link_url` | `#727888` | `#787E8C` |

---

## 2. Shared Cross-Platform Iconography Registry

No UI chrome should use raw ASCII symbols (`×`, `<`, `>`, `+`, `⏰`, `[|]`) or geometric placeholder boxes:
- **Desktop**: Uses embedded crisp **Lucide 24×24 SVG icons** (`stroke="currentColor"`, `stroke-width="1.65"`, `stroke-linecap="round"`, `stroke-linejoin="round"`) stored in `assets/icons/*.svg` and rendered natively via `gpui::svg()`.
- **Android**: Uses **Material Symbols / `Icons.Rounded.*`** paired with optical `20.dp–24.dp` vector drawables in `48.dp` accessible touch targets.

| Semantic Action / Concept | Desktop SVG Asset (`assets/icons/*.svg`) | Desktop Size | Android Icon (`Icons.Rounded.*` / Vector) |
| --- | --- | --- | --- |
| Toggle `Sidebar` | `panel-left.svg` | `15px` | `Icons.Rounded.Menu` |
| Toggle `NoteListPane` | `layout-list.svg` | `15px` | `Icons.Rounded.ViewAgenda` |
| Toggle `PropertiesDrawer` | `panel-right.svg` | `15px` | `Icons.Rounded.Tune` / `Info` |
| Open `CommandPalette` / Search | `search.svg` | `14px` | `Icons.Rounded.Search` |
| New `Note` / `+` | `plus.svg` | `15px` | `Icons.Rounded.Add` / `EditNote` |
| `Journals` destination | `calendar-days.svg` | `15px` | `Icons.Rounded.CalendarToday` |
| `All Notes` destination | `files.svg` | `15px` | `Icons.Rounded.Description` |
| `MemoryGallery` destination | `images.svg` | `15px` | `Icons.Rounded.PhotoLibrary` |
| `MoodInsights` destination | `bar-chart-3.svg` | `15px` | `Icons.Rounded.Insights` |
| `Favorites` / Starred | `star.svg` (outline / filled dot) | `14px` | `Icons.Rounded.Star` / `StarOutline` |
| `Folders` | `folder.svg` / `folder-open.svg` | `14px` | `Icons.Rounded.Folder` |
| `Tags` | `hash.svg` | `14px` | `Icons.Rounded.Tag` |
| `Archive` | `archive.svg` | `14px` | `Icons.Rounded.Archive` |
| `Trash` | `trash-2.svg` | `14px` | `Icons.Rounded.DeleteOutline` |
| Back / Forward history | `chevron-left.svg`, `chevron-right.svg` | `14px` | `Icons.AutoMirrored.Rounded.ArrowBack` / `ChevronRight` |
| Close tab / modal / card | `x.svg` | `12px–14px` | `Icons.Rounded.Close` |
| Sort order | `arrow-up-down.svg` | `13px` | `Icons.Rounded.SwapVert` |
| Pin note | `pin.svg` | `13px` | `Icons.Rounded.PushPin` |
| Lock / `AppLock` / Vault | `lock.svg`, `unlock.svg`, `shield-check.svg` | `14px` | `Icons.Rounded.Lock` / `Fingerprint` |
| `Reminder` bell / clock | `bell.svg` | `13px` | `Icons.Rounded.NotificationsActive` |
| `NoteHistory` clock/diff | `history.svg` | `14px` | `Icons.Rounded.History` |
| `Backlink` link | `link-2.svg` | `13px` | `Icons.Rounded.Link` |
| GitHub Sync status | `cloud-check.svg`, `refresh-cw.svg`, `cloud-off.svg`, `alert-triangle.svg` | `14px` | `CloudDone`, `Sync`, `CloudOff`, `WarningAmber` |
| Theme toggle | `sun.svg` / `moon.svg` | `15px` | `Icons.Rounded.LightMode` / `DarkMode` |
| Editor Bold / Italic / Underline | `bold.svg`, `italic.svg`, `underline.svg` | `14px` | `FormatBold`, `FormatItalic`, `FormatUnderlined` |
| Font / Size / Text Color / Highlight | `type.svg`, `a-large-small.svg`, `palette.svg`, `highlighter.svg` | `14px` | `FontDownload`, `FormatSize`, `FormatColorText`, `BorderColor` |
| Checklist / Table / Code / Clear | `check-square.svg`, `eraser.svg`, `code-2.svg`, `image-plus.svg` | `14px` | `CheckBox`, `FormatClear`, `Code`, `AddPhotoAlternate` |
| Weather / Location chips | `cloud-sun.svg`, `map-pin.svg` | `13px` | `WbSunny`, `LocationOn` |
| `ZenMode` expand/collapse | `maximize-2.svg`, `minimize-2.svg` | `14px` | *(Desktop-only)* |
| Export / Share | `share.svg`, `download.svg` | `14px` | `Icons.Rounded.IosShare` |
| Window controls (Win/Linux) | `minus.svg`, `square.svg`, `x.svg` | `12px` | *(OS system bars)* |

---

## 3. Shared Motion Language & Accessibility Curve

Motion communicates spatial relationships and state continuity without delaying keyboard or touch input:

| Motion Preset | Desktop (`gpui::SpringConfig` / `Animation`) | Android (`spring` / `MotionScheme`) | Trigger Context |
| --- | --- | --- | --- |
| **Snappy Toggle** | `SpringConfig::new(520.0, 36.0, 1.0)` (~140ms settle) | `FastSpatial`: `dampingRatio = 0.6f, stiffness = 800f` | Mood emoji selection, Bold/Italic pill press, pin toggle, checkmark pop |
| **Pane Slide** | `SpringConfig::new(340.0, 32.0, 1.0)` (~220ms settle) | `DefaultSpatial`: `dampingRatio = 0.8f, stiffness = 380f` | Desktop `Sidebar`/`NoteListPane`/`PropertiesDrawer` expand; Android `HorizontalFloatingToolbar` expand/collapse |
| **Sheet / Screen Spatial** | `Animation::new(180ms).with_easing(ease_out_quint)` | `SlowSpatial`: `dampingRatio = 0.8f, stiffness = 200f` | `CommandPalette` fade+scale (`0.96 -> 1.0`), `ModalBottomSheet` slide, `SharedTransitionLayout` card-to-editor morph |
| **Ambient Loop** | `Animation::new(900ms).repeat()` | `rememberInfiniteTransition` linear `1000ms` | Active GitHub Sync icon rotation (`0..360°`) |
| **Reduced Motion** | GPUI `App::reduce_motion` auto-snaps `with_animation` & `with_spring` | Respect `Settings.Global.ANIMATOR_DURATION_SCALE == 0` -> instant `snap()` | Accessibility & motion-sensitivity compliance |
