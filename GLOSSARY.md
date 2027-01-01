# FOLIO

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
An optional local directory mirrored to the user's private GitHub repository; `.md` files and referenced image files under `assets/` participate in sync, while standalone `Note`s outside it remain local-only.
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
_Avoid_: Collection, BookmarkGroup

**Memory**:
An image file stored under `assets/` and anchored inside a `Note` or daily `Journal` as a visual moment of the day, positionable across the full page width with surrounding text wrapping around or breaking across it.
_Avoid_: Attachment, Sticker, MediaObject

**FormatToolbar**:
The formatting bar above an editor `Pane` for selecting font family, size, font style (`Bold`/`Italic`/`Underline`), text color, background highlight, image insertion, defaults, and raw-source view.
_Avoid_: Ribbon, RichBar, StyleMenu

**ActiveTypingStyle**:
The per-`Note`/`Tab` active typography, color, and highlight configuration applied on the go to newly typed words when the cursor has no selection in Live View; it persists across editor focus clicks, blank-line placement, `Enter` newlines, and `Tab` switches until explicitly cleared or moved into an existing styled span.
_Avoid_: PendingStyle, BrushState, TypingFormat

**NoteListPane**:
The middle list `Pane` (between `Sidebar` and the editor) showing filter/sort controls, optional `ActivityHeatmap`, and summary cards for matching `Note`s or `Journal` entries.
_Avoid_: MiddleBar, FeedList, IndexPanel

**PropertiesDrawer**:
The contextual inspector panel for the active `Note` or `Journal` displaying metadata and actions (`Tag`s, `ColorLabel`, pin, `Archive`, `Reminder`, `Backlink`s, `NoteHistory`, lock state, export, and `Trash`).
_Avoid_: InfoSheet, MetaModal

**Tag**:
A user-assigned topic keyword (such as `#work` or `#gratitude`) attached to a `Note` or `Journal` for cross-folder filtering.
_Avoid_: Label, Category

**ColorLabel**:
An optional color accent assigned to a `Note` or `Journal` for visual grouping and `Sidebar` color filtering.
_Avoid_: HighlightColor, SwatchTag

**Archive**:
A read-friendly holding state that hides older `Note`s from default `All Notes` lists while keeping them searchable and synced.
_Avoid_: HiddenNotes, ColdStorage

**Trash**:
A recoverable soft-delete holding area where removed `Note`s and folders remain restorable until permanently deleted or auto-purged.
_Avoid_: RecycleBin, DeletedFolder

**NoteHistory**:
Per-note timestamped revision snapshots enabling side-by-side comparison and restoration of earlier versions of a `Note` or `Journal`.
_Avoid_: VersionLog, Backups

**LockedNote**:
A `Note` or `Journal` whose body content is encrypted client-side with the user's Vault key before storage on disk or remote sync.
_Avoid_: SecretNote, PrivateFile

**AppLock**:
Application-level access protection requiring a PIN, passphrase, or device biometrics upon launch or idle timeout, paired with optional screen-capture privacy.
_Avoid_: LoginGate, ScreenPin

**Reminder**:
A scheduled one-time or recurring notification attached to a `Note` or daily `Journal` habit.
_Avoid_: Alarm, NotificationJob

**Backlink**:
An automatic inbound reference showing which other `Note`s or `Journal`s link to the currently open item.
_Avoid_: InboundRef, Citation

**ActivityHeatmap**:
A monthly/calendar grid visualizing daily writing and `Mood` activity across `Journal`s and `Note`s.
_Avoid_: ContributionGraph, CalendarWidget

**MemoryGallery**:
A visual browser indexing all `Memory` images across the `SyncFolder`, filterable by date and linked back to their parent `Note` or `Journal`.
_Avoid_: MediaLibrary, PhotoRoll

**MoodInsights**:
Summary charts and streak/distribution views derived from daily `Mood` ratings and optional weather/context tags across `Journal`s.
_Avoid_: SentimentDashboard, EmotionReport

**SyncBackend**:
An interchangeable remote storage adapter (currently backed by a private GitHub repository) responsible for synchronizing `Note`s, `Journal`s, `Memory` assets, `Trash`, and `NoteHistory`.
_Avoid_: CloudDriver, SyncService
