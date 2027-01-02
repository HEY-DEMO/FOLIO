# Platform-Native Desktop and Android UI Shells Over Shared Core

`Status: accepted` (refines [ADR 0007](0007-android-jetpack-compose-with-rust-uniffi.md), [ADR 0011](0011-three-pane-notesnook-shell-and-plain-markdown-metadata.md))

Earlier iterations ported FOLIO's Desktop layout (`TopTabBar`, full-width chip bars, `Ln/Col/CRLF` footer `StatusBar`, and text/emoji icons) directly onto Android and kept Desktop built out of flat bordered boxes with ASCII glyphs. We decided to decouple Desktop and Android visual presentation into idiomatic platform-native shells while keeping `crates/folio-core` and `crates/folio-ffi` semantics strictly synchronized with `main`:

- **Desktop (`src/ui/`, GPUI)**: Adopts a modern studio PKM workspace ("Tactile Studio" — layered surface elevation, `assets/icons/*.svg` Lucide vector glyphs via `gpui::svg()`, `gpui::AnimationExt` spring physics (`with_spring`/`with_animation`), a centered `720px` editorial writing measure, `CommandPalette` (`Ctrl+K`), and `ZenMode`), retaining multi-tab 3-pane desktop productivity (`Sidebar` + `NoteListPane` + centered `Editorial Canvas` + slide-over `PropertiesDrawer`).
- **Android (`android/`, Jetpack Compose)**: Adopts a mobile-first **Material 3 Expressive** shell — edge-to-edge layout, 4-destination `NavigationBar` (`NavigationRail` on `>= 600dp`), a bottom-sheet open-notes switcher instead of a phone top tab strip, keyboard-docked floating `FormatToolbar` pill with `28.dp` modal picker sheets, and `Ln/Col/CRLF` metadata relocated out of bottom chrome into contextual header/inspector metadata — without requiring changes to `folio-core` or breaking `folio-ffi` compatibility with `main`.

## Consequences

- UI components and animation primitives live exclusively in platform presentation layers (`src/ui/` and `android/app/.../ui/`) while preserving identical domain behavior, file format compatibility, and sync behavior across devices.
- Future cross-device features remain rooted in `crates/folio-core` first (`docs/blueprints/architecture.md`), surfaced through Desktop and Android UI idioms independently.
