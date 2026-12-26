# Markdown Notepad

A cross-platform, file-first Markdown notepad focused on fast raw-text editing with clean extension seams for future features.

## Language

**Note**:
A single Markdown item open in the application, either backed by a `.md` file on disk or an unsaved scratch note.
_Avoid_: Document, File (when referring to the app entity)

**TextBuffer**:
The in-memory editable text state of a Note, including its text content, cursor and selection, undo/redo history, line-ending style, and dirty state.
_Avoid_: Buffer, EditorState, Content

**Tab**:
A switchable slot in a Window that presents an open Note.
_Avoid_: Page, Sheet

**Pane**:
A layout region inside a Window that renders a view onto a Note (such as the raw Markdown editor or a future rendered preview).
_Avoid_: Panel, Split

**Window**:
A top-level application shell (desktop window or mobile screen) hosting Tabs, Panes, and optional layout slots such as a status bar or sidebar.
_Avoid_: Frame, Shell

**SyncFolder**:
An optional local directory mirrored to the user's private GitHub repository; `.md` files inside it participate in sync, while standalone `Note`s outside it remain local-only.
_Avoid_: Vault, SyncVault, Workspace

**ConflictCopy**:
A sibling Markdown file (`<name>.conflict-<timestamp>.md`) written inside a `SyncFolder` when a remote sync edit collides on overlapping lines with a local edit, preserving both versions without inserting Git conflict markers.
_Avoid_: MergeFile, DuplicateNote

**Sidebar**:
A collapsible left navigation panel (or slide-over drawer on mobile) inside a `Window` that lists `SyncFolder` folders and `Note`s, favorites, search results, and settings.
_Avoid_: Drawer, FileExplorer, TreePanel

**Journal**:
A date-keyed daily Markdown `Note` (`journals/YYYY-MM-DD.md`) presented with a weekly date strip and auto-saved on idle or date switching.
_Avoid_: DailyNote, DiaryEntry

**Mood**:
A 1-to-5 bad-to-best day rating (`😞` to `🤩`) recorded in a `Journal`'s Markdown frontmatter (`mood: N`).
_Avoid_: Sentiment, Score, Reaction

**FavoriteCategory**:
A named group of starred `Note`s or `Journal`s in the `Sidebar`, starting with `"Default"` when no custom categories exist.
_Avoid_: Collection, BookmarkGroup, Tag
