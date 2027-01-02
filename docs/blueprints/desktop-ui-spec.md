# Desktop GPUI UI Redesign Specification (`folio-new-look`)

Architectural and visual specification for FOLIO's redesigned Desktop shell (`src/ui/`), grounded in modern craft writing/PKM studio apps (**Craft**, **Bear 2**, **Linear**, **Zed**) and built natively on **GPUI (`gpui-pre = 0.3.12`)** with embedded Lucide SVG icons and velocity-preserving springs.

Backend modules in `crates/folio-core/` and `src/app/` remain synced with `main` (zero breaking schema or sync changes).

---

## 1. Layout Architecture & Spatial Wireframe

```text
+---------------------------------------------------------------------------------------------------+
| [panel-left] [Logo] | [📅 Journals] [roadmap.md • ×] [+]      [⌘K Search] [↻ Sync] [☾] [⚙] [- □ ×]|  <- 40px TitleBar
+------------------+---------------------------+--------------------------------------+-------------+
| Sidebar (232px)  | NoteListPane (284px)      | Main Editorial Pane (flex_1)         | Properties  |
| [◀][▶] [New +]   | Journals         [↑↓] [+] |   ┌──────────────────────────────┐   | (292px)     |
|                  | ┌───────────────────────┐ |   │  FormatToolbar (floating/bar)│   | Pin / Arch  |
| 🔍 Quick Find    | │ January 2027   <   > │ |   └──────────────────────────────┘   | ColorLabel  |
| 📅 Journals      | │ S M T W T F S  (grid) │ |                                      | Tags (#...) |
| 🗂️ All Notes   42 | └───────────────────────┘ |       ┌── max_w(720px) centered ─┐   | Reminder    |
| ★  Favorites   5 |                           |       │  < Sun 27 .. [Fri 1] .. >  │   | Backlinks   |
| 🖼  Memories   12 | PINNED                    |       │  Jan 1, 2027  [Today]  ★   │   | History/Diff|
| 📦 Archive     3 | ┌───────────────────────┐ |       │  ☀ Sunny · Home  Mood(1-5)│   | Lock / Exp  |
| 🗑  Trash       1 | │┃ Design System     📌 │ |       ├────────────────────────────┤   | Trash       |
|                  | │┃ Warm paper + Craft…  │ |       │                            │   |             |
| TAGS             | │┃ 2h · #ui #design     │ |       │   Editorial Prose Canvas   │   |             |
|  #work        8  | └───────────────────────┘ |       │   (72ch measure, 1.65 lh,  │   |             |
|  #journal    19  | RECENT                    |       │    inline spans, memories) │   |             |
| COLORS           |   ...                     |       │                            │   |             |
|  ● Blue  ● Gold  |                           |       └────────────────────────────┘   |             |
| FOLDERS          |                           |             [142w · Synced · Raw]      |             |
+------------------+---------------------------+--------------------------------------+-------------+
```

### 1.1 Responsive Breakpoints & `ZenMode`

| Window Width / Mode | `Sidebar` | `NoteListPane` | `PropertiesDrawer` | Shortcut |
| --- | --- | --- | --- | --- |
| **`>= 1280px` (Studio Full)** | Docked push (`232px`) | Docked push (`284px`) | Optional right push (`292px`) | `Ctrl+\`, `Ctrl+Shift+L`, `Ctrl+I` |
| **`920..1279px` (Focused)** | Collapsible push (`220px`) | Collapsible push (`264px`) | Slide-over overlay (`292px` + scrim) | Auto-collapses `Sidebar` when Properties opens |
| **`< 920px` (Compact)** | Slide-over overlay (`232px`) | Slide-over overlay (`284px`) | Slide-over overlay (`292px`) | Auto-dismisses on note selection |
| **`ZenMode` (`Ctrl+Shift+Z`)** | Hidden (`0px`) | Hidden (`0px`) | Hidden (`0px`) | Hides `TabStrip` chrome into subtle top fade; centers `max_w(720px)` canvas |

---

## 2. SVG Asset Pipeline (`AssetSource` + `gpui::svg()`)

Replace all ASCII glyphs (`×`, `<`, `>`, `+`, `[| ]`, `⏰`) with Lucide vector SVGs baked directly into the `folio` binary without requiring network fetches or external icon fonts:

- **Directory**: `assets/icons/*.svg` (24×24 viewBox, `stroke="currentColor"`, `stroke-width="1.65"`, round linecap/linejoin).
- **Implementation Module**: `src/ui/icons.rs`
  - Embeds icons via `rust_embed::RustEmbed` (`#[folder = "assets"]`) implementing `gpui::AssetSource` (registered in `main.rs` via `application().with_assets(FolioAssets)`), OR zero-new-dep `include_bytes!("../../assets/icons/<name>.svg")` helpers caching `gpui::svg().data(...)`!
  - Note: Using `include_bytes!` + `FolioIcon` enum (`pub fn icon(kind: FolioIcon, size_px: f32, color: Hsla) -> Svg`) guarantees `--offline` builds need **zero** Cargo.lock changes while retaining full `gpui::svg().data(...)` caching (verified in `gpui-pre 0.3.12` `src/elements/svg.rs:51`).

---

## 3. Component-by-Component Element Metadata

All measurements align to a strict **4px spatial grid** (`4, 8, 12, 16, 20, 24, 32, 48px`).

### 3.1 `WindowTitleBar` & `TabStrip` (`src/ui/tab_bar.rs`)

| Element / ID | Dimensions & Spacing | Visual Tokens | Typography & Icon | Interaction & States |
| --- | --- | --- | --- | --- |
| `titlebar-root` | `w: full`, `h: 40px`, `px: 10px`, `gap: 8px`, `border_b: 1px` | `bg.chrome`, `border.hairline` | — | `WindowControlArea::Drag` across spacer gaps; `min`/`max`/`close` right-aligned (`32×28px` buttons) |
| `sidebar-toggle-btn` | `28×28px`, `radius: 7px` | Active: `accent.soft` + `accent.primary`; Idle: transparent -> `bg.hover` | `panel-left.svg` (`15px`) | Toggles `Sidebar`; `Ctrl+\` |
| `notelist-toggle-btn` | `28×28px`, `radius: 7px` | Active: `accent.soft`; Idle -> `bg.hover` | `layout-list.svg` (`15px`) | Toggles `NoteListPane`; `Ctrl+Shift+L` |
| `journals-tab-pill` | `h: 30px`, `px: 11px`, `radius: 8px`, `gap: 6px` | Active: `bg.card_selected` + `1px border.subtle`; Idle -> `bg.hover` | `calendar-days.svg` (`14px`) + `"Journals"` `12.5px Medium` | Switches to active daily `Journal` (`Ctrl+J`) |
| `tab-pill-<id>` | `h: 30px`, `min_w: 96px`, `max_w: 204px`, `px: 10px`, `radius: 8px` | Active: `bg.card_selected` + top/bottom subtle shadow + `2px` bottom pill indicator `accent.primary`; Idle: transparent -> `bg.hover` | `file-text.svg` (`13px`) + title (`12.5px Medium`, truncated) + dirty `6px` dot (`accent.primary`) + close `x.svg` (`12px`, appears on active/hover) | Click selects tab; middle-click or `x` closes with dirty check |
| `new-tab-btn` | `28×28px`, `radius: 7px` | Transparent -> `bg.hover` | `plus.svg` (`14px`, `text.secondary`) | Opens new scratch `Note` (`Ctrl+T`) |
| `cmd-palette-trigger` | `h: 28px`, `w: 170px`, `px: 9px`, `radius: 7px`, `gap: 6px` | `bg.canvas` (`0.65` opacity) + `1px border.subtle` | `search.svg` (`13px`) + `"Search or run…"` `12px` + right `⌘K` / `Ctrl K` kbd pill `10.5px` | Opens `CommandPalette` (`Ctrl+K`) |
| `sync-pill-btn` | `h: 28px`, `px: 10px`, `radius: 7px`, `gap: 6px` | `bg.card` + `1px border.subtle` | `cloud-check.svg` / `refresh-cw.svg` (spinning when `Syncing`) / `cloud-off.svg` + status text `12px Medium` | Click opens `SyncModal`; status text color tracks semantic sync token |
| `zen-mode-btn` & `theme-btn` & `props-btn` | `28×28px` each, `radius: 7px` | Transparent -> `bg.hover` (active `accent.soft`) | `maximize-2.svg`, `sun.svg`/`moon.svg`, `panel-right.svg` (`15px`) | `Ctrl+Shift+Z`, `Ctrl+Shift+T`, `Ctrl+I` |

### 3.2 `Sidebar` (`src/ui/sidebar.rs`)

| Element / ID | Dimensions & Spacing | Visual Tokens | Typography & Icon | Interaction & States |
| --- | --- | --- | --- | --- |
| `sidebar-container` | Animated `w: 0 -> 232px`, `px: 10px`, `py: 10px`, `gap: 12px` | `bg.chrome`, right `1px border.hairline` | — | Smooth `with_spring` width & fade (`SpringConfig::new(340.0, 32.0, 1.0)`) |
| Workspace header row | `h: 32px`, `px: 8px`, `gap: 8px` | Transparent | `FOLIO` mini logo (`18px` rounded-`4px`) + workspace name / GitHub `@user` (`12.5px SemiBold`) + `<` `>` history buttons (`24×24px`, `chevron-left.svg` / `chevron-right.svg`) | Back/forward `TabHistoryTracker`; clicking workspace opens `SyncModal` |
| Primary Nav group (`Journals`, `All Notes`, `Favorites`, `MemoryGallery`, `Archive`, `Trash`) | Each row `h: 30px`, `px: 8px`, `radius: 7px`, `gap: 8px` | Selected: `accent.soft` + `accent.primary` text/icon; Idle -> `bg.hover` | Left SVG (`14px`) + label (`13px Medium`) + right count badge (`11px`, `text.muted`) | Filters `NoteListPane` or opens `MemoryGallery` overlay |
| `Tags` / `Colors` / `FavoriteCategories` / `Folders` sections | Section header `h: 24px`, `px: 8px`; items `h: 28px`, `px: 8px`, `radius: 6px` | Hover `bg.hover`; active `accent.soft` | Uppercase tracked section title `10.5px SemiBold` (`0.06em`, `text.muted`) + `+` quick-create icon; items use `hash.svg`, `10px` color dot, `star.svg`, `folder.svg` | Inline create input (`NewCategory` / `NewFolder` / `NewNote`) renders rounded input box with `1px accent.primary` border |
| Bottom utility strip (`MoodInsights`, `Backup ZIP`, `AppLock`) | `h: 32px` total row, `pt: 8px`, `border_t: 1px border.subtle` | Compact icon+label pill buttons (`radius: 6px`) | `bar-chart-3.svg`, `download.svg`, `lock.svg` (`13.5px`) | Triggers `MoodInsightsModal`, ZIP export, immediate `AppLock` |

### 3.3 `NoteListPane` & `NoteCard` (`src/ui/note_list_pane.rs`)

| Element / ID | Dimensions & Spacing | Visual Tokens | Typography & Icon | Interaction & States |
| --- | --- | --- | --- | --- |
| `notelist-container` | Animated `w: 0 -> 284px`, `px: 12px`, `py: 10px`, `gap: 10px` | `bg.list_pane`, right `1px border.hairline` | — | Driven by `with_spring`; collapsible via `Ctrl+Shift+L` |
| Header & Filter bar | Header `h: 30px` + inline search pill `h: 32px`, `radius: 8px` | Search field: `bg.card`, `1px border.subtle` (focused `1.5px accent.primary`) | Scope title (`14px SemiBold`), `arrow-up-down.svg` sort pill (`Recent` / `Created` / `A–Z`), `plus.svg` create button | Typing filters live index `<10ms` |
| `ActivityHeatmap` card | `p: 10px`, `radius: 10px`, `1px border.subtle` | `bg.card`; 7×N tile grid (`18×18px` tiles, `4px` radius, `3px` gap) | Month title `12px SemiBold`, streak flame/bar badge, `<` `>` chevrons | Hover shows day tooltip; click opens that day's `Journal`; mood tint from Table 1.4 |
| `NoteCard` (`note-card-<idx>`) | `p: 10px 12px`, `min_h: 72px`, `radius: 10px`, `gap: 4px`, left `3px` accent bar for `ColorLabel` | Selected: `bg.card_selected` + `1.5px accent.primary` border; Idle: `bg.card` (`0.6` alpha) + `1px border.subtle` -> Hover `bg.hover` | Title `13.5px SemiBold` (`text.primary`) + pin/lock/mood badge; 2-line preview `12px` (`17px` lh, `text.secondary`); meta row `11px` (`text.muted`) + up to 2 tag chips | Click opens note/journal; Pin section pinned cleanly above Recent |

### 3.4 Central Editorial Writing Pane (`src/ui/journal_view.rs` & `src/ui/editor_view.rs`)

Instead of stretching prose across 1000px+, live & journal views center prose inside an editorial reading container (`max_w(px(740.0))`, horizontal padding `32px`):

| Element / ID | Dimensions & Spacing | Visual Tokens | Typography & Icon | Interaction & States |
| --- | --- | --- | --- | --- |
| `format-toolbar` | Floating centered pill or compact top strip: `h: 38px`, `px: 10px`, `radius: 10px`, `gap: 4px` (or full-width sleek `38px` `bg.chrome` bar with `1px border.hairline`) | Group pills inside `bg.card`; active `B`/`I`/`U`/font/size/color highlights `accent.soft` + `accent.primary` text | `type.svg` Font dropdown (`12.5px`), `Size` (`12px`), `bold.svg`, `italic.svg`, `underline.svg`, `palette.svg`, `highlighter.svg`, `eraser.svg`, `image-plus.svg`, `code-2.svg` Raw toggle | Driven by active cursor/selection `ActiveTypingStyle`; dropdown menus use `anchored()` / `deferred()` with crisp `8px` cards |
| `journal-week-strip` | Centered inside `max_w(720px)`, `h: 58px`, `gap: 6px` | Today ring: `1px accent.primary`; Selected day pill: `accent.primary` solid (`radius: 10px`); Entry dot: `5px` circle | Day short name `11px Medium`, Day number `15px SemiBold` | Preserves FOLIO's signature `Sun..Sat` bar (`<` / `>`); snappy spring scale on active day |
| `journal-header-row` | `max_w(720px)`, `pt: 12px`, `pb: 8px`, `gap: 10px` | `Today` pill: `accent.soft`; `Favorite` pill: `bg.card` + `1px border.subtle`; Weather/Location chips: subtle `bg.card` | Date title `24px Bold` (`-0.02em` tracking); 5 Mood buttons (`34×34px` rounded pills, active fills mood tonal tint + `1.5px` ring) | Clicking mood animates bounce scale (`1.0 -> 1.15 -> 1.0`); `Favorite` opens category popover |
| `journal-empty-card` | `max_w(520px)`, `p: 32px`, `radius: 14px`, dashed or `1px border.subtle` | `bg.card` (`0.7` alpha) | `calendar-days.svg` (`28px` in `48px` circle `accent.soft`) + title `16px SemiBold` + primary `Create Daily Journal` button (`h: 36px`, `px: 18px`, `radius: 8px`, `accent.primary`) | Enter / Click creates today's daily note immediately |
| `editorial-canvas` | Centered `max_w(740px)`, `px: 32px`, `py: 20px` | Canvas background `bg.canvas`; blockquotes have `3px` `accent.primary` bar + tinted bg; code blocks have `bg.code_block`, `radius: 10px`, top-right Copy pill | Default UI sans (`Inter` / `Segoe UI`) or user `editor_font_family` (`15–16px`, `1.65` line height); H1 `26px Bold`, H2 `21px SemiBold`, H3 `17px SemiBold` | Checklists clickable with `check-square.svg` styling; `Memory` cards (`12px` radius, subtle shadow, corner `x.svg` close pill, 8px edge drag handles, middle drag 2D Square wrap) |
| `status-bar` | Compact `h: 26px`, `px: 14px`, `border_t: 1px border.hairline` (hidden cleanly in `ZenMode`) | `bg.chrome`, muted metadata `11.5px` | Left: breadcrumb path (`folders / file.md`); Right: `Ln/Col`, word & char count, `LF/CRLF`, clickable Sync pill | Keeps status cleanly unobtrusive without stealing vertical room |

### 3.5 `PropertiesDrawer` & `DiffViewer` (`src/ui/properties_drawer.rs`)

| Element / ID | Dimensions & Spacing | Visual Tokens | Layout & Controls |
| --- | --- | --- | --- |
| `properties-drawer` | `w: 292px`, `px: 14px`, `py: 12px`, `gap: 14px`, left `1px border.hairline` | `bg.chrome` | Slide-in `with_spring`; section cards (`bg.card`, `10px` radius, `p: 10px`) for **Quick Toggles** (`Pin`, `Archive`, `Lock Note`), **ColorLabel** (8 circular `22px` swatches + `2px` selection ring), **Tags** (pill chips + inline add), **Reminder** (preset + custom date/time input), **Backlinks & Links** (clickable `[[wikilink]]` rows), **NoteHistory** (revision timeline list + green/red `diff.added_bg`/`diff.removed_bg` hunk viewer + `Restore` button), **Export** (`.md`, `.html`, `.zip`), and `Trash` danger button |

### 3.6 `CommandPalette` (`Ctrl+K`) & Overlays

| Overlay | Size & Radius | Backdrop & Animation | Features |
| --- | --- | --- | --- |
| **`CommandPalette`** (`src/ui/command_palette.rs`) | Centered `w: 580px`, `max_h: 440px`, `mt: 88px`, `radius: 12px` | `bg.scrim` backdrop; `bg.elevated` + `1px border.hairline` + shadow; `with_animation(160ms)` scale `0.97 -> 1.0` & alpha | Unified instant fuzzy search over Notes, `#Tags`, Journals (`today`, `yesterday`, `YYYY-MM-DD`), and Actions (`Toggle Zen Mode`, `Sync Now`, `New Note`, `Toggle Theme`, `Lock App`) with Up/Down/Enter keyboard nav |
| **`MemoryGallery`** (`src/ui/insights_gallery.rs`) | Modal `860×620px`, `radius: 14px` | `bg.scrim` + `bg.elevated`; responsive 3–4 column photo grid (`10px` radius tiles, date badge, hover zoom) + Lightbox with "Open Parent Note" CTA | Preserves all asset scanning + safe lightbox |
| **`MoodInsightsModal`** (`src/ui/insights_gallery.rs`) | Modal `680×520px`, `radius: 14px` | Period chips (`7d` / `30d` / `All`), streak & average hero cards, proportional mood distribution bars, Daily Journal Habit reminder switch & time control | Preserves `analytics` + `reminders` |
| **`AppLockOverlay` / `VaultModal` / `SyncModal`** | Centered card `420–480px`, `radius: 14px` | Focused modal elevation + `lock.svg` / `shield-check.svg` hero header + clear status banners | Zero backend auth changes (PAT flow preserved) |

---

## 4. Complete GPUI Animation Matrix (`gpui-pre 0.3.12`)

Every animation uses `gpui::AnimationExt` (`with_spring` / `with_animation`) and automatically skips frames when `App::reduce_motion` is enabled:

| Transition | Element ID Pattern | GPUI API & Config | Start -> End Values |
| --- | --- | --- | --- |
| `Sidebar` open/close | `"sidebar-spring"` | `.with_spring(..., SpringAnimation::new(SpringConfig::new(340.0, 32.0, 1.0)).to(target_w))` | Width `0.0px <-> 232.0px`, content opacity `0.0 <-> 1.0` |
| `NoteListPane` open/close | `"notelist-spring"` | `.with_spring(..., SpringAnimation::new(SpringConfig::new(340.0, 32.0, 1.0)).to(target_w))` | Width `0.0px <-> 284.0px` |
| `PropertiesDrawer` slide | `"props-spring"` | `.with_spring(..., SpringAnimation::new(SpringConfig::new(360.0, 34.0, 1.0)).to(target_w))` | Width `0.0px <-> 292.0px` |
| `Mood` button tap pop | `"mood-pop-<n>"` | `.with_spring(..., SpringAnimation::new(SpringConfig::new(520.0, 28.0, 1.0)).from(0.88).to(1.0))` | Visual size/scale pulse `0.88 -> 1.0` on selection |
| `CommandPalette` / Modals open | `"modal-enter-<id>"` | `.with_animation(..., Animation::new(Duration::from_millis(160)).with_easing(ease_out_quint), ...)` | Opacity `0.0 -> 1.0`, top offset `-8px -> 0px` |
| Syncing spinner | `"sync-spin"` | `svg().with_animation("sync-spin", Animation::new(Duration::from_millis(950)).repeat(), |s, t| s.with_transformation(Transformation::rotate(percentage(t))))` | Continuous `0..360°` rotation only while `SyncStatus::Syncing` |
| Toast banner slide-in | `"toast-enter"` | `.with_animation(..., Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint), ...)` | Opacity `0.0 -> 1.0`, translateY `-6px -> 0px` |
