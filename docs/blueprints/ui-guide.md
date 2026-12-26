# UI Component Spec & Nano Banana Visual Guide

Visual and structural reference for the v1 `ui/` layer built on raw `gpui` (modern minimalist desktop aesthetic, unified title + tab bar, dark theme primary showcase with full dark/light `Theme` token definitions).

---

## 1. v1 Component Inventory (Mapped to `src/ui/`)

Every visible element and transient state in v1 maps directly to a module in `src/ui/`:

| Component | Module | Responsibility |
| --- | --- | --- |
| **Root `Window` Shell** | `src/ui/window.rs` | Outer 12px rounded window frame (or OS-native frame), 1px outer hairline border, vertical flex stack: Unified Top Bar → Banner Slot (hidden when empty) → Horizontal Content (`Sidebar` + `EditorView`) → `StatusBar`. |
| **Unified Title + `Tab` Bar** | `src/ui/tab_bar.rs` | Single `40px` top strip combining the `[| ]` `Sidebar` toggle, app identity icon, pinned `Journals` calendar tab + horizontal scrollable `Tab` strip, `+` New Note (`Ctrl+T` / `Ctrl+N`) button, right-aligned utility icons (Open folder/file, Save, **GitHub Login / Sync** pill, Theme Sun/Moon toggle), and platform window controls (`─`, `□`, `×` right-aligned on Windows/Linux; traffic lights left-aligned on macOS). |
| **`Sidebar`** | `src/ui/sidebar.rs` | Collapsible `248px` left navigation panel (`0px ↔ 248px` slide animation) with `<` / `>` tab history arrows, `SyncFolder` / `@username` header, `Search` filter + `+` New Note, `All Notes`, `Journals`, `Settings & GitHub Sync`, named `FavoriteCategory` groups (`+ Cat`), and `Folders` tree (`+ Folder`, `+ Note`, per-folder `+`). |
| **`JournalView` (Daily `Pane`)** | `src/ui/journal_view.rs` | Default main pane showing a Sunday–Saturday Week Strip (`< Sun 20 .. Sat 26 >`), `Dec 26, 2026` + `Today` header alongside a dedicated top `Mood` selector (`😞 😕 😐 🙂 🤩`) and `Favorite` (`☆` / `★`) category picker, dashed `"No Journal / Create Daily Journal"` empty-state card (shown when missing or empty on disk), or embedded auto-saving `EditorView` for `journals/YYYY-MM-DD.md` with Save/Discard prompt if left empty. |
| **`Tab` Item (`tab_pill`)** | `src/ui/primitives/mod.rs` & `tab_bar.rs` | Displays file title (`roadmap.md`), active bottom/top `2px` accent bar or elevated background, dirty indicator (`6px` accent dot `•` replacing or next to `×` when `TextBuffer` has unsaved changes), and close `×` button on hover/active. |
| **`EditorView` (Main `Pane`)** | `src/ui/editor_view.rs` | Full-width raw Markdown canvas with `24px` horizontal padding, left line-number gutter (`48px`–`56px`, right-aligned tabular monospace numerals), soft active-line background highlight, `2px` accent caret, translucent selection highlight, syntax-styled Markdown spans, and a thin `8px` vertical overlay scrollbar. |
| **`StatusBar`** | `src/ui/status_bar.rs` | `26px` bottom bar with `1px` top border. Left side: relative/short file path (`notes/roadmap.md`) + unsaved badge if dirty. Right side: cursor position (`Ln 14, Col 28`), live stats (`142 words · 890 chars`), encoding (`UTF-8`), line ending (`LF` / `CRLF`), format label (`Markdown`), and clickable GitHub sync status pill. |
| **`SyncModal` (GitHub Sync)** | `src/ui/sync_modal.rs` | Centered `460px` setup and account dialog opened from the top-bar `GitHub Login` / `Sync` pill or `StatusBar` indicator (OAuth Device Flow + optional single-repo PAT fallback, `SyncFolder` picker, `Sync Now`, and `Disconnect`). |
| **`ToastBanner` (Transient)** | `src/ui/primitives/mod.rs` | Non-intrusive inline banner anchored at the top of `EditorView` (below the tab bar) or bottom-right corner for non-fatal `StorageError` messages (e.g., unreadable non-UTF-8 file, save failed) with a dismiss `×` button. |
| **`ConfirmModal` (Destructive)** | `src/ui/primitives/mod.rs` | Centered `380px` dialog with dimmed backdrop shown only for destructive choices: closing a dirty `Tab` (*Save / Don't Save / Cancel*) or saving over an externally modified file (*Overwrite / Cancel*). |
| **UI Primitives** | `src/ui/primitives/mod.rs` | Shared `gpui` building blocks: `icon_button`, `tab_pill`, `badge`, `divider`, `toast_banner`, `modal`. |

---

## 2. Layout Geometry & Typography

- **Window**: Default `1200×760` (`min 640×420`), `10px` corner radius, subtle elevation shadow.
- **Unified Top Bar**: `40px` height, `1px` bottom border, `8px` horizontal padding, `4px` gap between tabs. Tabs: `30px`–`32px` tall, `6px` top/pill radius, `12px` horizontal padding, max width `200px` with ellipsis truncation.
- **Line-Number Gutter**: `52px` width, `16px` right padding before text starts, subtle `1px` separator or pure whitespace separation.
- **Editor Canvas**: Full available width, `24px` horizontal inner padding, `16px` top padding, `1.6` line height (`24px` row height at `15px` font).
- **Status Bar**: `26px` height, `12px` horizontal padding, `12px` gap between metadata items, subtle `1px` top border.
- **Typography**:
  - **UI Chrome** (`Tab` titles, buttons, `StatusBar`, `ConfirmModal`): Clean geometric sans-serif (`Inter` / `Segoe UI Variable` / `SF Pro Text`), `12px`–`13px`, medium weight (`500`) for active tab, regular (`400`) for inactive chrome.
  - **Editor & Gutter**: Crisp programming monospace (`JetBrains Mono` / `Cascadia Mono` / `SF Mono`), `15px` editor text, `13px` line numbers with `tabular-nums`.

---

## 3. `Theme` Color Tokens (Dark & Light)

### Dark Theme (Primary Mockup)

| Token | Hex | Usage |
| --- | --- | --- |
| `bg.canvas` | `#18181B` | Main `EditorView` background |
| `bg.chrome` | `#1F1F24` | Unified top bar, `StatusBar`, inactive UI surface |
| `bg.tab_active` | `#27272E` | Active `Tab` background |
| `bg.tab_hover` | `#23232A` | Hovered inactive `Tab` |
| `bg.active_line` | `#202027` | Subtle highlight behind the cursor's current line |
| `bg.selection` | `#2563EB40` | Text selection highlight (25% opacity blue) |
| `border.hairline` | `#2B2B33` | `1px` dividers between bars, modals, and scrollbar track |
| `text.primary` | `#E4E4E7` | Body Markdown text and active `Tab` label |
| `text.secondary` | `#A1A1AA` | Inactive `Tab` labels, `StatusBar` metadata |
| `text.muted` | `#52525B` | Line numbers, dimmed Markdown syntax punctuation (`#`, `*`, `` ` ``) |
| `accent.primary` | `#60A5FA` | Active tab indicator, cursor caret, dirty dot `•`, links, primary button |
| `syntax.heading` | `#C4B5FD` | Heading text (`#`, `##`) — bold weight (`700`) |
| `syntax.emphasis` | `#FCD34D` | Bold / italic inner text (`**bold**`, `*italic*`) |
| `syntax.code_fg` / `bg` | `#5EEAD4` / `#232931` | Inline `` `code` `` text + subtle rounded pill fill; fenced code block tint |
| `syntax.quote` | `#94A3B8` | `> Blockquote` text + `2px` vertical left accent bar |
| `syntax.list_marker` | `#60A5FA` | Bullet `-`, numbered `1.`, and checkbox `[x]` tokens |
| `status.error` | `#F87171` | Error `ToastBanner` accent and destructive modal button |

### Light Theme (Secondary `Theme` Preset)

| Token | Hex | Usage |
| --- | --- | --- |
| `bg.canvas` | `#FAFAFA` | Main `EditorView` background |
| `bg.chrome` | `#F1F2F4` | Unified top bar, `StatusBar` |
| `bg.tab_active` | `#FFFFFF` | Active `Tab` background |
| `bg.active_line` | `#F0F4F8` | Subtle active cursor line tint |
| `border.hairline` | `#E4E4E7` | `1px` dividers |
| `text.primary` | `#18181B` | Body Markdown text |
| `text.secondary` | `#52525B` | Inactive `Tab` labels, `StatusBar` |
| `text.muted` | `#A1A1AA` | Line numbers, dimmed Markdown punctuation |
| `accent.primary` | `#2563EB` | Active tab bar, cursor, dirty dot, links |
| `syntax.heading` | `#6D28D9` | Heading text (bold) |
| `syntax.emphasis` | `#B45309` | Bold / italic text |
| `syntax.code_fg` / `bg` | `#0F766E` / `#E6F4F1` | Inline `` `code` `` and fenced blocks |

---

## 4. Ready-to-Paste Nano Banana Prompt

Copy and paste the prompt below directly into Nano Banana (recommended aspect ratio: **16:9** or **16:10**):

```text
Straight-on 2D flat orthographic desktop UI design render of a minimalist, modern Markdown notepad application built in Rust/GPUI (inspired by Zed editor and Bear app clarity), centered cleanly on a subtle dark neutral slate background (#0F0F12) with a soft drop shadow, NO 3D angle, NO laptop hardware, NO desk clutter, razor-sharp crisp readable UI typography.

DARK THEME PALETTE:
- Editor canvas: deep charcoal #18181B
- Unified top bar and bottom status bar: elevated dark slate #1F1F24
- Subtle 1px hairline dividers: #2B2B33
- Accent color: calm slate-blue #60A5FA

TOP UNIFIED TITLE + TAB BAR (40px height):
- Left: minimal monochrome geometric notepad app icon, followed by 3 clean horizontal tabs:
  1. Active tab "roadmap.md" with #27272E background, thin 2px #60A5FA top accent indicator, crisp white sans-serif text (#E4E4E7), and subtle close "×" icon.
  2. Inactive tab "meeting-notes.md" in muted gray (#A1A1AA) with a small 6px slate-blue unsaved dot (•) indicator.
  3. Inactive tab "scratch.md" in muted gray (#A1A1AA), plus a minimal "+" new tab icon button next to it.
- Right: minimal monochrome outline icons for Open Folder/File, Save, and Light/Dark Theme toggle, followed by clean Windows-style right-aligned window controls (─, □, ×).

MAIN EDITOR AREA (full-width raw Markdown text editor with 24px inner padding):
- Left gutter: low-contrast muted gray (#52525B) right-aligned tabular monospace line numbers (1 to 22) with generous spacing.
- Soft subtle active-line highlight (#202027) on line 14 with a sharp 2px slate-blue text cursor (#60A5FA).
- Thin minimal vertical scrollbar (8px) on the far right edge.
- Crisp JetBrains Mono style monospace raw Markdown syntax highlighting (explicitly showing Markdown punctuation symbols in dimmed gray #52525B, NOT WYSIWYG):
  - Line 1: "# Markdown Notepad v1" in bold soft lavender (#C4B5FD) with dimmed "#"
  - Line 3: "> Fast, file-first editing with clean GPUI architecture." with soft muted slate text (#94A3B8) and a thin vertical quote bar
  - Line 5: "## Core Milestones" in bold soft lavender (#C4B5FD) with dimmed "##"
  - Line 7: "- [x] Wrap `TextBuffer` around ropey with **UTF-8** normalization" (blue list/checkbox marker #60A5FA, teal inline code pill `TextBuffer` #5EEAD4 on #232931 fill, warm amber **UTF-8** #FCD34D)
  - Line 8: "- [ ] Add syntax highlight spans via [pulldown-cmark](https://docs.rs)" (sky-blue link #60A5FA, dimmed URL)
  - Lines 10-14: Fenced Rust code block (```rust ... ```) subtly tinted in #1D1E24 showing clean 4-line Rust struct snippet.

BOTTOM STATUS BAR (26px height, 1px top hairline border #2B2B33):
- Left: "notes/roadmap.md" in muted sans-serif (#A1A1AA).
- Right: cleanly spaced metadata items "Ln 14, Col 28   142 words · 890 chars   UTF-8   LF   Markdown" in crisp #A1A1AA sans-serif text.

Overall mood: ultra-clean, high-craft developer tool UI, balanced whitespace, zero visual bloat, no sidebars, no floating popups, no watermarks.
```

### Negative Constraints (if your Nano Banana UI has a negative prompt box)

```text
3D perspective, angled mockup, laptop frame, hands, desk background, blurry text, gibberish letters, WYSIWYG rich text without markdown symbols, cluttered toolbars, ribbon UI, neon cyberpunk colors, file tree sidebar, split preview pane, modal popup.
```
