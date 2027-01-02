package app.folio.notes.ui

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.folio.notes.FolioApplication
import app.folio.notes.rich.ActiveTypingStyle
import app.folio.notes.rich.LiveCursorState
import app.folio.notes.rich.RichBlockView
import app.folio.notes.rich.RichStyle
import app.folio.notes.rich.StylePatch
import app.folio.notes.rich.applyRawEdit
import app.folio.notes.rich.mapRichBlocks
import app.folio.notes.rich.toFfiPatch
import app.folio.notes.rich.toFfiStyle
import app.folio.notes.rich.toRichStyle
import app.folio.notes.sync.FolioReminderWorker
import app.folio.notes.sync.FolioSyncWorker
import app.folio.notes.ui.components.PendingSwipeUndo
import app.folio.notes.update.PendingUpdateInstall
import app.folio.notes.update.UpdateUiStatus
import app.folio.notes.update.canInstallUpdate
import app.folio.notes.ui.components.SettingsCategory
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.folio_ffi.FolioAppLockStatus
import uniffi.folio_ffi.FolioAuthMode
import uniffi.folio_ffi.FolioDailyReminderConfig
import uniffi.folio_ffi.FolioDiffHunk
import uniffi.folio_ffi.FolioEngine
import uniffi.folio_ffi.FolioFavoriteCategory
import uniffi.folio_ffi.FolioFfiException
import uniffi.folio_ffi.FolioHighlightSpan
import uniffi.folio_ffi.FolioHistoryRevision
import uniffi.folio_ffi.FolioImageAlign
import uniffi.folio_ffi.FolioImageWrap
import uniffi.folio_ffi.FolioJournalState
import uniffi.folio_ffi.FolioLiveEnhancements
import uniffi.folio_ffi.FolioLoadedNote
import uniffi.folio_ffi.FolioMemoryGalleryItem
import uniffi.folio_ffi.FolioMonthHeatmap
import uniffi.folio_ffi.FolioMoodInsights
import uniffi.folio_ffi.FolioNoteCard
import uniffi.folio_ffi.FolioNoteListFilter
import uniffi.folio_ffi.FolioNoteListScope
import uniffi.folio_ffi.FolioNoteMetadata
import uniffi.folio_ffi.FolioNoteMetadataPatch
import uniffi.folio_ffi.FolioNoteRelations
import uniffi.folio_ffi.FolioNoteSortOrder
import uniffi.folio_ffi.FolioReminderItem
import uniffi.folio_ffi.FolioSidebarSnapshot
import uniffi.folio_ffi.FolioSyncReport
import uniffi.folio_ffi.FolioSyncStatus
import uniffi.folio_ffi.FolioTextStats
import uniffi.folio_ffi.FolioTrashItem
import uniffi.folio_ffi.FolioUpdateInfo
import uniffi.folio_ffi.FolioWeekDay
import uniffi.folio_ffi.FolioWorkspaceFacets
import java.io.File
import java.time.LocalDate

data class NoteTabUi(
    val id: Long,
    val path: String?,
    val contentUri: Uri?,
    val title: String,
    val value: TextFieldValue,
    val savedText: String,
    val lineEnding: String,
    val mtimeMs: ULong?,
    val spans: List<FolioHighlightSpan>,
    val stats: FolioTextStats,
    val richBlocks: List<RichBlockView> = emptyList(),
) {
    val isDirty: Boolean get() = value.text != savedText
}

class TabHistoryTracker {
    private val entries = mutableListOf<Long>()
    private var cursor: Int? = null

    fun visit(tabId: Long) {
        val cur = cursor
        if (cur != null) {
            if (entries.getOrNull(cur) == tabId) return
            while (entries.size > cur + 1) {
                entries.removeAt(entries.lastIndex)
            }
        }
        entries.add(tabId)
        cursor = entries.lastIndex
    }

    fun remove(tabId: Long) {
        val curId = cursor?.let { entries.getOrNull(it) }
        entries.removeAll { it == tabId }
        cursor = if (entries.isEmpty()) {
            null
        } else {
            val found = curId?.let { id -> entries.indexOf(id).takeIf { it >= 0 } }
            found ?: entries.lastIndex
        }
    }

    fun canGoBack(): Boolean = (cursor ?: 0) > 0
    fun canGoForward(): Boolean = cursor?.let { it + 1 < entries.size } ?: false

    fun goBack(): Long? {
        val cur = cursor ?: return null
        if (cur <= 0) return null
        val next = cur - 1
        cursor = next
        return entries.getOrNull(next)
    }

    fun goForward(): Long? {
        val cur = cursor ?: return null
        if (cur + 1 >= entries.size) return null
        val next = cur + 1
        cursor = next
        return entries.getOrNull(next)
    }
}

sealed class SidebarInlineMode {
    data object NewCategory : SidebarInlineMode()
    data object NewFolder : SidebarInlineMode()
    data class NewNoteInFolder(val folderRel: String?) : SidebarInlineMode()
}

sealed class PendingModalUi {
    data class EmptyJournalPrompt(val targetIsoDate: String, val targetWeekAnchorIso: String) : PendingModalUi()
    data class CloseDirtyTab(val tabId: Long, val title: String) : PendingModalUi()
    data class OverwriteModified(val tabId: Long, val targetPath: String) : PendingModalUi()
}

data class SyncModalUi(
    val isConnected: Boolean,
    val username: String?,
    val repoName: String,
    val syncFolderPath: String,
    val patInput: String,
    val discoveredOwner: String?,
    val accessibleRepos: List<String>,
    val authMode: FolioAuthMode?,
    val busy: Boolean,
    val errorMessage: String?,
)

internal fun relativeDisplayPath(fullPath: String, syncFolderPath: String): String {
    val normFull = fullPath.replace('\\', '/')
    val normBase = syncFolderPath.replace('\\', '/').trimEnd('/')
    return if (normBase.isNotEmpty() && normFull.startsWith("$normBase/")) {
        normFull.removePrefix("$normBase/")
    } else {
        normFull
    }
}

data class FolioUiState(
    val darkMode: Boolean = true,
    val journalsActive: Boolean = true,
    val tabs: List<NoteTabUi> = emptyList(),
    val activeTabId: Long? = null,
    val canGoBack: Boolean = false,
    val canGoForward: Boolean = false,
    val selectedDateIso: String = "",
    val weekAnchorIso: String = "",
    val weekDays: List<FolioWeekDay> = emptyList(),
    val journalState: FolioJournalState? = null,
    val journalValue: TextFieldValue = TextFieldValue(""),
    val journalSpans: List<FolioHighlightSpan> = emptyList(),
    val journalStats: FolioTextStats = FolioTextStats(1u, 1u, 0u, 0u, 1u),
    val journalExplicitlyKept: Boolean = false,
    val favPickerOpen: Boolean = false,
    val sidebar: FolioSidebarSnapshot = FolioSidebarSnapshot(emptyList(), emptyList(), emptyList()),
    val searchQuery: String = "",
    val showAllNotes: Boolean = true,
    val favoritesExpanded: Boolean = true,
    val foldersExpanded: Boolean = true,
    val inlineInputMode: SidebarInlineMode? = null,
    val inlineInputText: String = "",
    val syncStatus: FolioSyncStatus = FolioSyncStatus.NotConnected,
    val syncFolderPath: String = "sync_repo",
    val githubUsername: String? = null,
    val syncModal: SyncModalUi? = null,
    val pendingModal: PendingModalUi? = null,
    val toastMessage: String? = null,
    val journalRichBlocks: List<RichBlockView> = emptyList(),
    val rawMode: Boolean = false,
    val activeStyle: RichStyle = RichStyle(),
    val liveCursor: LiveCursorState? = null,
    val selectedImageStartUtf16: Int? = null,
    val editorFontFamily: String = "monospace",
    val editorFontSize: Float = 15f,
    val editorTextColor: String? = null,
    val editorAccentColor: String? = null,
    val defaultHighlightColor: String? = null,
    val listViewOpen: Boolean = false,
    val listTrashMode: Boolean = false,
    val trashItems: List<FolioTrashItem> = emptyList(),
    val listScope: FolioNoteListScope = FolioNoteListScope.Journals,
    val listSort: FolioNoteSortOrder = FolioNoteSortOrder.UPDATED_DESC,
    val listSearchQuery: String = "",
    val noteCards: List<FolioNoteCard> = emptyList(),
    val pendingSwipeUndo: PendingSwipeUndo? = null,
    val heatmapYear: Int = LocalDate.now().year,
    val heatmapMonth: Int = LocalDate.now().monthValue,
    val heatmap: FolioMonthHeatmap? = null,
    val facets: FolioWorkspaceFacets = FolioWorkspaceFacets(emptyList(), emptyList()),
    val propertiesSheetOpen: Boolean = false,
    val noteHistory: List<FolioHistoryRevision> = emptyList(),
    val selectedRevisionId: String? = null,
    val diffHunks: List<FolioDiffHunk> = emptyList(),
    val noteRelations: FolioNoteRelations = FolioNoteRelations(emptyList(), emptyList()),
    val insightsOpen: Boolean = false,
    val insightsWindowDays: UInt? = 30u,
    val moodInsights: FolioMoodInsights? = null,
    val galleryOpen: Boolean = false,
    val galleryFilter: String = "",
    val galleryItems: List<FolioMemoryGalleryItem> = emptyList(),
    val lightboxIndex: Int? = null,
    val dailyReminder: FolioDailyReminderConfig = FolioDailyReminderConfig(false, 20u, 0u),
    val reminders: List<FolioReminderItem> = emptyList(),
    val dismissedReminderIds: Set<String> = emptySet(),
    val appLockStatus: FolioAppLockStatus = FolioAppLockStatus(false, false, 5u, true),
    val appLocked: Boolean = false,
    val appLockError: String? = null,
    val settingsOpen: Boolean = false,
    val settingsCategory: SettingsCategory = SettingsCategory.APPEARANCE,
    val noteLockDialogOpen: Boolean = false,
    val lockedNoteError: String? = null,
    val lockedDiskPaths: Set<String> = emptySet(),
    val tempUnlockedPaths: Set<String> = emptySet(),
    val checkUpdatesOnStartup: Boolean = true,
    val currentVersion: String = "",
    val updateStatus: UpdateUiStatus = UpdateUiStatus.Idle,
    val pendingUpdateInstall: PendingUpdateInstall? = null,
) {
    val activeTab: NoteTabUi? get() = tabs.firstOrNull { it.id == activeTabId }
    val activeCanonicalPath: String?
        get() {
            val raw = if (journalsActive || activeTab == null) {
                journalState?.takeIf { it.exists }?.filePath
            } else {
                activeTab?.path
            } ?: return null
            return runCatching { File(raw).canonicalPath }.getOrDefault(File(raw).absolutePath)
        }
    val isActiveLockedOnDisk: Boolean get() = activeCanonicalPath?.let { it in lockedDiskPaths } == true
    val isActiveTempUnlocked: Boolean get() = activeCanonicalPath?.let { it in tempUnlockedPaths } == true
    val showLockedNoteCard: Boolean get() = isActiveLockedOnDisk && !isActiveTempUnlocked
}

class FolioViewModel(application: Application) : AndroidViewModel(application) {
    private val app: FolioApplication = application as FolioApplication
    private val engine: FolioEngine get() = requireNotNull(app.engine) { app.startupError ?: "Rust backend unavailable" }

    private val _state = MutableStateFlow(FolioUiState())
    val state: StateFlow<FolioUiState> = _state.asStateFlow()

    private val history = TabHistoryTracker()
    private var nextTabId = 1L
    private var nextScratchNum = 1
    private var journalAutosaveJob: Job? = null
    private var debounceSyncJob: Job? = null
    private var syncInFlight = false
    private var journalDirty = false
    private var journalSavedBody = ""
    private var journalSavedMood: UByte? = null
    private val activeTyping = ActiveTypingStyle()
    private val tempUnlockedRaw = mutableMapOf<String, String>()
    private var backgroundedAtMs: Long? = null
    private var currentVersionName: String = "1.0.0"
    private var updateCheckInFlight = false
    private var pendingUpdateApk: PendingUpdateInstall? = null
    private var updateRequestCounter = 0L

    init {
        viewModelScope.launch {
            val today = withContext(Dispatchers.IO) { engine.todayIso() }
            val versionName = withContext(Dispatchers.IO) {
                runCatching {
                    app.packageManager.getPackageInfo(app.packageName, 0).versionName
                }.getOrNull().orEmpty().ifBlank { "1.0.0" }
            }
            currentVersionName = versionName
            val cfg = withContext(Dispatchers.IO) { engine.config() }
            val appLock = withContext(Dispatchers.IO) { engine.appLockStatus() }
            val initStatus = withContext(Dispatchers.IO) { engine.initialSyncStatus() }
            val weekDays = withContext(Dispatchers.IO) { engine.weekDays(today) }
            val rawJournal = withContext(Dispatchers.IO) { engine.loadJournal(today) }
            val (journal, initLockedPaths) = sanitizeLoadedJournal(rawJournal, emptySet())
            val sidebar = withContext(Dispatchers.IO) { engine.scanSidebar("") }
            val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(journal.body) }
            val stats = withContext(Dispatchers.IO) {
                engine.textStats(journal.body, journal.body.length.toUInt())
            }
            val richBlocks = withContext(Dispatchers.IO) {
                mapRichBlocks(engine.richDocument(journal.body))
            }
            val parsedToday = runCatching { LocalDate.parse(today) }.getOrNull() ?: LocalDate.now()
            val noteCards = withContext(Dispatchers.IO) {
                engine.queryNoteList(
                    FolioNoteListFilter(
                        scope = FolioNoteListScope.Journals,
                        searchQuery = "",
                        sort = FolioNoteSortOrder.UPDATED_DESC,
                    ),
                )
            }
            val heatmap = withContext(Dispatchers.IO) {
                engine.monthlyHeatmap(parsedToday.year, parsedToday.monthValue.toUInt())
            }
            val facets = withContext(Dispatchers.IO) { engine.workspaceFacets() }
            withContext(Dispatchers.IO) { runCatching { engine.purgeExpiredTrash() } }
            val trash = withContext(Dispatchers.IO) { runCatching { engine.listTrash() }.getOrDefault(emptyList()) }
            val dailyCfg = withContext(Dispatchers.IO) {
                runCatching { engine.dailyJournalReminder() }
                    .getOrDefault(FolioDailyReminderConfig(false, 20u, 0u))
            }
            val rems = withContext(Dispatchers.IO) {
                runCatching { engine.listReminders() }.getOrDefault(emptyList())
            }
            FolioReminderWorker.scheduleChecks(app)
            journalSavedBody = journal.body
            journalSavedMood = journal.mood
            journalDirty = false

            _state.update {
                it.copy(
                    darkMode = cfg.darkMode,
                    selectedDateIso = today,
                    weekAnchorIso = today,
                    weekDays = weekDays,
                    journalState = journal,
                    journalValue = TextFieldValue(journal.body, TextRange(journal.body.length)),
                    journalSpans = spans,
                    journalStats = stats,
                    journalRichBlocks = richBlocks,
                    sidebar = sidebar,
                    syncStatus = initStatus,
                    syncFolderPath = cfg.syncFolderPath,
                    githubUsername = cfg.githubUsername,
                    editorFontFamily = cfg.editorFontFamily,
                    editorFontSize = cfg.editorFontSize,
                    editorTextColor = cfg.editorTextColor,
                    editorAccentColor = cfg.editorAccentColor,
                    defaultHighlightColor = cfg.defaultHighlightColor,
                    heatmapYear = parsedToday.year,
                    heatmapMonth = parsedToday.monthValue,
                    noteCards = noteCards,
                    heatmap = heatmap,
                    facets = facets,
                    trashItems = trash,
                    dailyReminder = dailyCfg,
                    reminders = rems,
                    appLockStatus = appLock,
                    appLocked = appLock.enabled && appLock.hasPin,
                    lockedDiskPaths = initLockedPaths,
                    checkUpdatesOnStartup = cfg.checkUpdatesOnStartup,
                    currentVersion = versionName,
                    updateStatus = UpdateUiStatus.Idle,
                    pendingUpdateInstall = null,
                )
            }
            if (initStatus !is FolioSyncStatus.NotConnected) {
                runLaunchPull()
            }
            startPeriodicSyncLoop()
            startPendingInstallLoop()
            if (cfg.checkUpdatesOnStartup) {
                checkForUpdates(manual = false)
            }
        }
    }

    private fun startPeriodicSyncLoop() {
        viewModelScope.launch {
            while (isActive) {
                val intervalMs = when (_state.value.syncStatus) {
                    is FolioSyncStatus.NotConnected -> 60_000L
                    is FolioSyncStatus.OfflinePending -> 20_000L
                    else -> 60_000L
                }
                delay(intervalMs)
                if (_state.value.syncStatus !is FolioSyncStatus.NotConnected && !syncInFlight) {
                    syncInFlight = true
                    val result = withContext(Dispatchers.IO) {
                        runCatching { engine.periodicSyncStep() }
                    }
                    syncInFlight = false
                    result.onSuccess { report ->
                        if (report != null) applySyncReport(report)
                    }
                }
            }
        }
    }

    private fun runLaunchPull() {
        viewModelScope.launch {
            if (syncInFlight) return@launch
            syncInFlight = true
            _state.update { it.copy(syncStatus = FolioSyncStatus.Syncing) }
            val result = withContext(Dispatchers.IO) {
                runCatching { engine.launchPull() }
            }
            syncInFlight = false
            result.fold(
                onSuccess = { applySyncReport(it) },
                onFailure = { err ->
                    _state.update {
                        it.copy(
                            syncStatus = FolioSyncStatus.Error(err.message ?: "Sync failed"),
                            toastMessage = err.message,
                        )
                    }
                },
            )
        }
    }

    private suspend fun applySyncReport(report: FolioSyncReport) {
        if (report.status is FolioSyncStatus.OfflinePending) {
            FolioSyncWorker.enqueueOfflineFlush(app)
        }
        val activeJournalPath = _state.value.journalState?.filePath
        val updatedSet = report.updatedPaths.map { File(it).canonicalPathOrSelf() }.toSet()
        if (activeJournalPath != null && File(activeJournalPath).canonicalPathOrSelf() in updatedSet && !journalDirty) {
            reloadJournalForDate(_state.value.selectedDateIso)
        } else {
            refreshWeekAndSidebar()
        }
        val msg = when {
            report.conflictCopies.isNotEmpty() ->
                "Sync conflict: saved ${report.conflictCopies.size} conflict copy file(s)"
            else -> _state.value.toastMessage
        }
        _state.update { it.copy(syncStatus = report.status, toastMessage = msg) }
    }

    private suspend fun refreshWeekAndSidebar() {
        val cur = _state.value
        val anchor = cur.weekAnchorIso.ifEmpty { engine.todayIso() }
        val q = cur.searchQuery
        val filter = FolioNoteListFilter(
            scope = cur.listScope,
            searchQuery = cur.listSearchQuery,
            sort = cur.listSort,
        )
        val (days, sidebar, cards, hm, facets, trash, rems) = withContext(Dispatchers.IO) {
            Tuple7Cache(
                engine.weekDays(anchor),
                engine.scanSidebar(q),
                engine.queryNoteList(filter),
                engine.monthlyHeatmap(cur.heatmapYear, cur.heatmapMonth.toUInt()),
                engine.workspaceFacets(),
                runCatching { engine.listTrash() }.getOrDefault(emptyList()),
                runCatching { engine.listReminders() }.getOrDefault(emptyList()),
            )
        }
        _state.update {
            it.copy(
                weekDays = days,
                sidebar = sidebar,
                noteCards = cards,
                heatmap = hm,
                facets = facets,
                trashItems = trash,
                reminders = rems,
            )
        }
    }

    private data class Tuple7Cache(
        val days: List<FolioWeekDay>,
        val sidebar: FolioSidebarSnapshot,
        val cards: List<FolioNoteCard>,
        val heatmap: FolioMonthHeatmap,
        val facets: FolioWorkspaceFacets,
        val trash: List<FolioTrashItem>,
        val reminders: List<FolioReminderItem>,
    )

    fun toggleListView(open: Boolean? = null) {
        _state.update { st ->
            val next = open ?: !st.listViewOpen
            st.copy(
                listViewOpen = next,
                listTrashMode = if (!next) false else st.listTrashMode,
            )
        }
        if (_state.value.listViewOpen) {
            viewModelScope.launch { refreshWeekAndSidebar() }
        }
    }

    fun setListScope(scope: FolioNoteListScope) {
        _state.update { it.copy(listScope = scope, listTrashMode = false) }
        viewModelScope.launch { refreshWeekAndSidebar() }
    }

    fun openTrashList() {
        _state.update { it.copy(listViewOpen = true, listTrashMode = true) }
        viewModelScope.launch { refreshWeekAndSidebar() }
    }

    fun restoreTrashItem(trashId: String) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.restoreFromTrash(trashId) }
            }.onSuccess { restoredPath ->
                refreshWeekAndSidebar()
                if (File(restoredPath).isFile) {
                    _state.update { it.copy(listViewOpen = false, listTrashMode = false) }
                    openNotePath(restoredPath)
                }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Restore failed") }
            }
        }
    }

    fun deleteTrashForever(trashId: String) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.deleteForever(trashId) }
            }.onSuccess {
                refreshWeekAndSidebar()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Delete failed") }
            }
        }
    }

    fun emptyTrash() {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.emptyTrash() }
            }.onSuccess { n ->
                refreshWeekAndSidebar()
                _state.update { it.copy(toastMessage = "Deleted $n trashed item(s) forever.") }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Empty trash failed") }
            }
        }
    }

    fun cycleListSort() {
        val next = when (_state.value.listSort) {
            FolioNoteSortOrder.UPDATED_DESC -> FolioNoteSortOrder.CREATED_DESC
            FolioNoteSortOrder.CREATED_DESC -> FolioNoteSortOrder.TITLE_ASC
            FolioNoteSortOrder.TITLE_ASC -> FolioNoteSortOrder.UPDATED_DESC
        }
        _state.update { it.copy(listSort = next) }
        viewModelScope.launch { refreshWeekAndSidebar() }
    }

    fun updateListSearch(query: String) {
        _state.update { it.copy(listSearchQuery = query) }
        viewModelScope.launch { refreshWeekAndSidebar() }
    }

    fun shiftHeatmapMonth(delta: Int) {
        val cur = _state.value
        val ym = LocalDate.of(cur.heatmapYear, cur.heatmapMonth, 1).plusMonths(delta.toLong())
        _state.update { it.copy(heatmapYear = ym.year, heatmapMonth = ym.monthValue) }
        viewModelScope.launch { refreshWeekAndSidebar() }
    }

    fun openCardFromList(card: FolioNoteCard) {
        val jDate = card.journalDate
        if (card.isJournal && jDate != null) {
            val d = runCatching { LocalDate.parse(jDate) }.getOrNull()
            _state.update {
                it.copy(
                    listViewOpen = false,
                    journalsActive = true,
                    heatmapYear = d?.year ?: it.heatmapYear,
                    heatmapMonth = d?.monthValue ?: it.heatmapMonth,
                )
            }
            selectJournalDate(jDate)
        } else {
            _state.update { it.copy(listViewOpen = false) }
            openNotePath(card.path)
        }
    }

    fun openHeatmapDate(isoDate: String) {
        _state.update { it.copy(listViewOpen = false, journalsActive = true) }
        selectJournalDate(isoDate)
    }

    fun archiveCardFromList(card: FolioNoteCard) {
        val nextArchived = !card.archived
        val patch = FolioNoteMetadataPatch(
            mood = null,
            moodClear = false,
            pinned = null,
            archived = nextArchived,
            locked = null,
            color = null,
            colorClear = false,
            addTag = null,
            removeTag = null,
            weather = null,
            weatherClear = false,
            location = null,
            locationClear = false,
            reminder = null,
            reminderClear = false,
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.updateNoteMetadataAtPath(card.path, patch) }
            }.onSuccess {
                refreshWeekAndSidebar()
                _state.update {
                    it.copy(
                        pendingSwipeUndo = PendingSwipeUndo.Archived(
                            path = card.path,
                            previousArchived = card.archived,
                            title = card.title,
                        ),
                    )
                }
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Archive update failed") }
            }
        }
    }

    fun trashCardFromList(card: FolioNoteCard) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.moveToTrash(card.path) }
            }.onSuccess { item ->
                val activeTabMatch = _state.value.tabs.firstOrNull { it.path == card.path }
                if (activeTabMatch != null) {
                    forceCloseTab(activeTabMatch.id)
                }
                refreshWeekAndSidebar()
                _state.update {
                    it.copy(
                        pendingSwipeUndo = PendingSwipeUndo.Trashed(
                            trashId = item.id,
                            title = item.title,
                        ),
                    )
                }
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Move to Trash failed") }
            }
        }
    }

    fun undoPendingSwipe() {
        val pending = _state.value.pendingSwipeUndo ?: return
        _state.update { it.copy(pendingSwipeUndo = null) }
        viewModelScope.launch {
            when (pending) {
                is PendingSwipeUndo.Trashed -> {
                    runCatching {
                        withContext(Dispatchers.IO) { engine.restoreFromTrash(pending.trashId) }
                    }.onSuccess {
                        refreshWeekAndSidebar()
                        scheduleDebouncedSync()
                    }
                }
                is PendingSwipeUndo.Archived -> {
                    val revertPatch = FolioNoteMetadataPatch(
                        mood = null,
                        moodClear = false,
                        pinned = null,
                        archived = pending.previousArchived,
                        locked = null,
                        color = null,
                        colorClear = false,
                        addTag = null,
                        removeTag = null,
                        weather = null,
                        weatherClear = false,
                        location = null,
                        locationClear = false,
                        reminder = null,
                        reminderClear = false,
                    )
                    runCatching {
                        withContext(Dispatchers.IO) { engine.updateNoteMetadataAtPath(pending.path, revertPatch) }
                    }.onSuccess {
                        refreshWeekAndSidebar()
                        scheduleDebouncedSync()
                    }
                }
            }
        }
    }

    fun dismissSwipeUndo() {
        _state.update { it.copy(pendingSwipeUndo = null) }
    }

    fun togglePropertiesSheet(open: Boolean? = null) {
        val nextOpen = open ?: !_state.value.propertiesSheetOpen
        _state.update { st -> st.copy(propertiesSheetOpen = nextOpen) }
        if (nextOpen) {
            refreshActivePropertiesContext()
        }
    }

    private fun refreshActivePropertiesContext() {
        val st = _state.value
        val isJournal = st.journalsActive || st.activeTab == null
        val path = if (isJournal) st.journalState?.filePath else st.activeTab?.path
        if (path == null || !File(path).isFile) {
            _state.update {
                it.copy(
                    noteHistory = emptyList(),
                    selectedRevisionId = null,
                    diffHunks = emptyList(),
                    noteRelations = FolioNoteRelations(emptyList(), emptyList()),
                )
            }
            return
        }
        val currentText = if (isJournal) {
            runCatching { File(path).readText() }.getOrDefault(st.journalValue.text)
        } else {
            st.activeTab?.value?.text.orEmpty()
        }
        viewModelScope.launch {
            val revs = withContext(Dispatchers.IO) {
                runCatching { engine.listNoteHistory(path) }.getOrDefault(emptyList())
            }
            val rels = withContext(Dispatchers.IO) {
                runCatching { engine.noteLinksAndBacklinks(path) }
                    .getOrDefault(FolioNoteRelations(emptyList(), emptyList()))
            }
            val validSel = _state.value.selectedRevisionId?.takeIf { sel -> revs.any { it.revId == sel } }
            val hunks = if (validSel != null) {
                withContext(Dispatchers.IO) {
                    runCatching { engine.diffNoteRevision(path, validSel, currentText) }
                        .getOrDefault(emptyList())
                }
            } else {
                emptyList()
            }
            _state.update {
                it.copy(
                    noteHistory = revs,
                    selectedRevisionId = validSel,
                    diffHunks = hunks,
                    noteRelations = rels,
                )
            }
        }
    }

    fun selectHistoryRevision(revId: String) {
        val st = _state.value
        val cur = st.selectedRevisionId
        if (cur == revId) {
            _state.update { it.copy(selectedRevisionId = null, diffHunks = emptyList()) }
            return
        }
        val isJournal = st.journalsActive || st.activeTab == null
        val path = (if (isJournal) st.journalState?.filePath else st.activeTab?.path) ?: return
        val currentText = if (isJournal) {
            runCatching { File(path).readText() }.getOrDefault(st.journalValue.text)
        } else {
            st.activeTab?.value?.text.orEmpty()
        }
        viewModelScope.launch {
            val hunks = withContext(Dispatchers.IO) {
                runCatching { engine.diffNoteRevision(path, revId, currentText) }
                    .getOrDefault(emptyList())
            }
            _state.update { it.copy(selectedRevisionId = revId, diffHunks = hunks) }
        }
    }

    fun restoreHistoryRevision(revId: String) {
        val st = _state.value
        val isJournal = st.journalsActive || st.activeTab == null
        val path = (if (isJournal) st.journalState?.filePath else st.activeTab?.path) ?: return
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.restoreNoteRevision(path, revId) }
            }.onSuccess { restored ->
                if (isJournal) {
                    reloadJournalForDate(st.selectedDateIso)
                } else {
                    val tabId = st.activeTabId ?: return@onSuccess
                    val cursor = restored.length
                    updateActiveText(
                        newValue = TextFieldValue(restored, TextRange(cursor)),
                        liveCursor = null,
                        syncTypingFromCursor = true,
                    )
                    _state.update { s ->
                        s.copy(tabs = s.tabs.map { if (it.id == tabId) it.copy(savedText = restored) else it })
                    }
                }
                refreshWeekAndSidebar()
                refreshActivePropertiesContext()
                _state.update { it.copy(toastMessage = "Restored snapshot.") }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Restore snapshot failed") }
            }
        }
    }

    fun moveActiveNoteToTrash() {
        val st = _state.value
        val isJournal = st.journalsActive || st.activeTab == null
        val path = (if (isJournal) st.journalState?.filePath else st.activeTab?.path) ?: return
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.moveToTrash(path) }
            }.onSuccess { item ->
                if (isJournal) {
                    reloadJournalForDate(st.selectedDateIso)
                } else {
                    st.activeTabId?.let { forceCloseTab(it) }
                }
                _state.update {
                    it.copy(
                        propertiesSheetOpen = false,
                        toastMessage = "Moved \"${item.title}\" to Trash.",
                    )
                }
                refreshWeekAndSidebar()
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Move to trash failed") }
            }
        }
    }

    fun openLinkedPathFromSheet(path: String) {
        _state.update { it.copy(propertiesSheetOpen = false) }
        openNotePath(path)
    }

    fun openMoodInsights(windowDays: UInt? = _state.value.insightsWindowDays) {
        viewModelScope.launch {
            val report = withContext(Dispatchers.IO) { engine.moodInsights(windowDays) }
            val daily = withContext(Dispatchers.IO) { engine.dailyJournalReminder() }
            _state.update {
                it.copy(
                    insightsOpen = true,
                    insightsWindowDays = windowDays,
                    moodInsights = report,
                    dailyReminder = daily,
                )
            }
        }
    }

    fun closeMoodInsights() {
        _state.update { it.copy(insightsOpen = false) }
    }

    fun openNoteFromInsightRel(relPath: String) {
        _state.update { it.copy(insightsOpen = false) }
        val base = _state.value.syncFolderPath
        val fullPath = File(base, relPath).absolutePath
        val name = File(relPath).nameWithoutExtension
        val isJournal = relPath.replace('\\', '/').startsWith("journals/")
        if (isJournal && name.length == 10) {
            _state.update { it.copy(listViewOpen = false, galleryOpen = false, journalsActive = true) }
            selectJournalDate(name)
        } else {
            _state.update { it.copy(listViewOpen = false, galleryOpen = false) }
            openNotePath(fullPath)
        }
    }

    fun toggleDailyJournalReminder() {
        val cur = _state.value.dailyReminder
        val nextEnabled = !cur.enabled
        viewModelScope.launch {
            val updated = withContext(Dispatchers.IO) {
                engine.setDailyJournalReminder(nextEnabled, cur.hour, cur.minute)
            }
            _state.update { it.copy(dailyReminder = updated) }
            refreshWeekAndSidebar()
            FolioReminderWorker.scheduleChecks(app)
        }
    }

    fun stepDailyReminderHour(delta: Int) {
        val cur = _state.value.dailyReminder
        val nextHour = (((cur.hour.toInt() + delta) % 24) + 24) % 24
        viewModelScope.launch {
            val updated = withContext(Dispatchers.IO) {
                engine.setDailyJournalReminder(cur.enabled, nextHour.toUByte(), cur.minute)
            }
            _state.update { it.copy(dailyReminder = updated) }
            refreshWeekAndSidebar()
            FolioReminderWorker.scheduleChecks(app)
        }
    }

    fun setDailyReminderMinute(minute: UByte) {
        val cur = _state.value.dailyReminder
        viewModelScope.launch {
            val updated = withContext(Dispatchers.IO) {
                engine.setDailyJournalReminder(cur.enabled, cur.hour, minute)
            }
            _state.update { it.copy(dailyReminder = updated) }
            refreshWeekAndSidebar()
            FolioReminderWorker.scheduleChecks(app)
        }
    }

    fun openMemoryGallery() {
        viewModelScope.launch {
            val items = withContext(Dispatchers.IO) { engine.scanMemoryGallery() }
            _state.update {
                it.copy(
                    listViewOpen = false,
                    galleryOpen = true,
                    galleryItems = items,
                    lightboxIndex = null,
                )
            }
        }
    }

    fun closeMemoryGallery() {
        _state.update { it.copy(galleryOpen = false, lightboxIndex = null) }
    }

    fun updateGalleryFilter(query: String) {
        _state.update { it.copy(galleryFilter = query, lightboxIndex = null) }
    }

    fun openLightbox(index: Int) {
        _state.update { it.copy(lightboxIndex = index) }
    }

    fun closeLightbox() {
        _state.update { it.copy(lightboxIndex = null) }
    }

    fun stepLightbox(delta: Int) {
        _state.update { st ->
            val needle = st.galleryFilter.trim().lowercase()
            val filtered = if (needle.isEmpty()) st.galleryItems else st.galleryItems.filter {
                it.alt.lowercase().contains(needle) ||
                    (it.parentTitle?.lowercase()?.contains(needle) == true) ||
                    (it.journalDate?.lowercase()?.contains(needle) == true)
            }
            val len = filtered.size
            val cur = st.lightboxIndex ?: return@update st
            if (len <= 0) return@update st
            val next = ((cur + delta) % len + len) % len
            st.copy(lightboxIndex = next)
        }
    }

    fun openGalleryParent(item: FolioMemoryGalleryItem) {
        val jDate = item.journalDate
        val pPath = item.parentPath
        _state.update { it.copy(galleryOpen = false, lightboxIndex = null) }
        if (item.isJournal && jDate != null) {
            _state.update { it.copy(journalsActive = true) }
            selectJournalDate(jDate)
        } else if (pPath != null) {
            openNotePath(pPath)
        }
    }

    fun openReminderTarget(rem: FolioReminderItem) {
        handleReminderTarget(rem.targetPath, rem.journalDate)
    }

    fun snoozeReminder(rem: FolioReminderItem) {
        val targetPath = rem.targetPath ?: return
        viewModelScope.launch {
            withContext(Dispatchers.IO) { engine.snoozeNoteReminder(targetPath, 15u) }
            _state.update { it.copy(dismissedReminderIds = it.dismissedReminderIds + rem.id) }
            refreshWeekAndSidebar()
        }
    }

    fun dismissReminder(id: String) {
        _state.update { it.copy(dismissedReminderIds = it.dismissedReminderIds + id) }
    }

    fun handleReminderTarget(path: String?, journalDate: String?) {
        if (!journalDate.isNullOrBlank()) {
            _state.update { it.copy(listViewOpen = false, galleryOpen = false, journalsActive = true) }
            selectJournalDate(journalDate)
        } else if (!path.isNullOrBlank() && File(path).isFile) {
            _state.update { it.copy(listViewOpen = false, galleryOpen = false) }
            openNotePath(path)
        }
    }

    fun activeNoteMetadata(st: FolioUiState = _state.value): FolioNoteMetadata {
        val isJournal = st.journalsActive || st.activeTab == null
        return if (isJournal) {
            val js = st.journalState
            val file = js?.filePath?.let { File(it) }
            val diskRaw = if (file != null && file.isFile) runCatching { file.readText() }.getOrNull() else null
            if (diskRaw != null) {
                engine.noteMetadata(diskRaw)
            } else {
                FolioNoteMetadata(js?.mood, false, false, false, null, emptyList(), null, null, null)
            }
        } else {
            val text = st.activeTab?.value?.text ?: ""
            engine.noteMetadata(text)
        }
    }

    fun patchActiveNoteMetadata(patch: FolioNoteMetadataPatch) {
        val st = _state.value
        val isJournal = st.journalsActive || st.activeTab == null
        viewModelScope.launch {
            if (isJournal) {
                val iso = st.selectedDateIso
                if (iso.isEmpty()) return@launch
                val js = if (st.journalState?.exists != true) {
                    withContext(Dispatchers.IO) { engine.createDailyJournal(iso) }
                } else {
                    st.journalState
                }
                val updatedMeta = withContext(Dispatchers.IO) {
                    engine.updateNoteMetadataAtPath(js.filePath, patch)
                }
                val refreshed = withContext(Dispatchers.IO) { engine.loadJournal(iso) }
                journalSavedMood = updatedMeta.mood
                _state.update { it.copy(journalState = refreshed) }
                refreshWeekAndSidebar()
                scheduleDebouncedSync()
            } else {
                val tab = st.activeTab ?: return@launch
                val updatedText = engine.applyMetadataToText(tab.value.text, patch)
                val wasDirty = tab.isDirty
                val cursor = tab.value.selection.end.coerceIn(0, updatedText.length)
                updateActiveText(
                    newValue = TextFieldValue(updatedText, TextRange(cursor)),
                    liveCursor = null,
                    syncTypingFromCursor = true,
                )
                if (!wasDirty && tab.path != null) {
                    saveActiveTab(force = false, closeAfter = false, targetTabId = tab.id)
                } else {
                    refreshWeekAndSidebar()
                }
            }
        }
    }

    fun toggleActiveNoteFavoriteCategory(categoryName: String) {
        val st = _state.value
        if (st.journalsActive || st.activeTab == null) {
            toggleJournalFavorite(categoryName)
            return
        }
        val path = st.activeTab?.path ?: return
        viewModelScope.launch {
            withContext(Dispatchers.IO) { engine.toggleFavorite(categoryName, path) }
            refreshWeekAndSidebar()
        }
    }

    private suspend fun reloadJournalForDate(isoDate: String, weekAnchor: String = _state.value.weekAnchorIso) {
        val rawJournal = withContext(Dispatchers.IO) { engine.loadJournal(isoDate) }
        val (journal, nextLocked) = sanitizeLoadedJournal(rawJournal, _state.value.lockedDiskPaths)
        val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(journal.body) }
        val stats = withContext(Dispatchers.IO) {
            engine.textStats(journal.body, journal.body.length.toUInt())
        }
        val richBlocks = withContext(Dispatchers.IO) {
            mapRichBlocks(engine.richDocument(journal.body))
        }
        journalSavedBody = journal.body
        journalSavedMood = journal.mood
        journalDirty = false
        activeTyping.clear()
        _state.update {
            it.copy(
                selectedDateIso = isoDate,
                weekAnchorIso = weekAnchor,
                journalState = journal,
                journalValue = TextFieldValue(journal.body, TextRange(journal.body.length)),
                journalSpans = spans,
                journalStats = stats,
                journalRichBlocks = richBlocks,
                journalExplicitlyKept = false,
                favPickerOpen = false,
                liveCursor = null,
                selectedImageStartUtf16 = null,
                activeStyle = RichStyle(),
                lockedDiskPaths = nextLocked,
                lockedNoteError = null,
            )
        }
        refreshWeekAndSidebar()
    }

    fun dismissToast() {
        _state.update { it.copy(toastMessage = null) }
    }

    fun toggleTheme() {
        val next = !_state.value.darkMode
        _state.update { it.copy(darkMode = next) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.setDarkMode(next) }
        }
    }

    fun openJournalsView() {
        activeTyping.clear()
        _state.update {
            it.copy(
                journalsActive = true,
                favPickerOpen = false,
                liveCursor = null,
                selectedImageStartUtf16 = null,
                activeStyle = RichStyle(),
            )
        }
        viewModelScope.launch {
            reloadJournalForDate(_state.value.selectedDateIso.ifEmpty { engine.todayIso() })
        }
    }

    fun shiftWeek(deltaWeeks: Int) {
        viewModelScope.launch {
            val anchor = _state.value.weekAnchorIso.ifEmpty { engine.todayIso() }
            val sel = _state.value.selectedDateIso.ifEmpty { anchor }
            val nextAnchor = withContext(Dispatchers.IO) { engine.shiftWeek(anchor, deltaWeeks) }
            val nextSel = withContext(Dispatchers.IO) { engine.shiftWeek(sel, deltaWeeks) }
            requestJournalDate(nextSel, nextAnchor)
        }
    }

    fun jumpToToday() {
        viewModelScope.launch {
            val today = withContext(Dispatchers.IO) { engine.todayIso() }
            requestJournalDate(today, today)
        }
    }

    fun selectJournalDate(isoDate: String) {
        requestJournalDate(isoDate, _state.value.weekAnchorIso)
    }

    private fun requestJournalDate(targetIso: String, targetAnchorIso: String) {
        val st = _state.value
        val curIso = st.selectedDateIso
        if (targetIso == curIso && targetAnchorIso == st.weekAnchorIso) return
        val js = st.journalState
        viewModelScope.launch {
            if (targetIso != curIso && js != null && js.exists && !st.journalExplicitlyKept) {
                val empty = withContext(Dispatchers.IO) {
                    engine.isJournalEmpty(curIso, st.journalValue.text, js.mood)
                }
                if (empty) {
                    _state.update {
                        it.copy(pendingModal = PendingModalUi.EmptyJournalPrompt(targetIso, targetAnchorIso))
                    }
                    return@launch
                }
            }
            flushActiveJournalNow()
            reloadJournalForDate(targetIso, targetAnchorIso)
        }
    }

    fun confirmEmptyJournalSave() {
        val modal = _state.value.pendingModal as? PendingModalUi.EmptyJournalPrompt ?: return
        _state.update { it.copy(pendingModal = null, journalExplicitlyKept = true) }
        viewModelScope.launch {
            flushActiveJournalNow(force = true)
            reloadJournalForDate(modal.targetIsoDate, modal.targetWeekAnchorIso)
        }
    }

    fun confirmEmptyJournalDiscard() {
        val modal = _state.value.pendingModal as? PendingModalUi.EmptyJournalPrompt ?: return
        val curIso = _state.value.selectedDateIso
        _state.update { it.copy(pendingModal = null) }
        viewModelScope.launch {
            withContext(Dispatchers.IO) { engine.discardEmptyJournal(curIso) }
            journalDirty = false
            reloadJournalForDate(modal.targetIsoDate, modal.targetWeekAnchorIso)
        }
    }

    fun dismissPendingModal() {
        _state.update { it.copy(pendingModal = null) }
    }

    fun createDailyJournal() {
        val iso = _state.value.selectedDateIso
        if (iso.isEmpty()) return
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.createDailyJournal(iso) }
            }.onSuccess { created ->
                val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(created.body) }
                val stats = withContext(Dispatchers.IO) {
                    engine.textStats(created.body, created.body.length.toUInt())
                }
                val richBlocks = withContext(Dispatchers.IO) {
                    mapRichBlocks(engine.richDocument(created.body))
                }
                journalSavedBody = created.body
                journalSavedMood = created.mood
                journalDirty = false
                activeTyping.clear()
                _state.update {
                    it.copy(
                        journalState = created,
                        journalValue = TextFieldValue(created.body, TextRange(created.body.length)),
                        journalSpans = spans,
                        journalStats = stats,
                        journalRichBlocks = richBlocks,
                        liveCursor = null,
                        selectedImageStartUtf16 = null,
                        activeStyle = RichStyle(),
                    )
                }
                refreshWeekAndSidebar()
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    private fun activeDocumentText(st: FolioUiState): String? =
        if (st.journalsActive || st.activeTab == null) st.journalValue.text else st.activeTab?.value?.text

    private fun activeDocumentValue(st: FolioUiState): TextFieldValue? =
        if (st.journalsActive || st.activeTab == null) st.journalValue else st.activeTab?.value

    private fun activeRichBlocks(st: FolioUiState): List<RichBlockView> =
        if (st.journalsActive || st.activeTab == null) st.journalRichBlocks else st.activeTab?.richBlocks.orEmpty()

    private fun shouldRouteStyledInsert(rawText: String, utf16Offset: Int, style: RichStyle): Boolean {
        val spanStyle = if (style.isEmpty) {
            engine.activeTypingStyleAt(rawText, utf16Offset.toUInt()).toRichStyle()
        } else {
            RichStyle()
        }
        return ActiveTypingStyle(style).shouldInsertStyled(spanStyle)
    }

    private fun applyActiveTypingToRawEdit(
        oldText: String,
        oldSelection: TextRange,
        next: TextFieldValue,
        style: RichStyle,
    ): TextFieldValue {
        if (!oldSelection.collapsed || next.text == oldText) return next
        if (next.text.length <= oldText.length) return next
        val start = oldSelection.start.coerceIn(0, oldText.length)
        val end = oldSelection.end.coerceIn(start, oldText.length)
        if (!shouldRouteStyledInsert(oldText, start, style)) return next
        val prefix = oldText.substring(0, start)
        val suffix = oldText.substring(end)
        if (!next.text.startsWith(prefix) || !next.text.endsWith(suffix)) return next
        val insertedEnd = next.text.length - suffix.length
        if (insertedEnd < prefix.length) return next
        val inserted = next.text.substring(prefix.length, insertedEnd)
        if (inserted.isEmpty() || inserted.contains('\n')) return next
        val edit = engine.insertStyledText(oldText, start.toUInt(), end.toUInt(), inserted, style.toFfiStyle())
        return TextFieldValue(edit.text, TextRange(edit.cursorUtf16.toInt()))
    }

    private fun updateActiveText(
        newValue: TextFieldValue,
        liveCursor: LiveCursorState? = _state.value.liveCursor,
        syncTypingFromCursor: Boolean = false,
        syncTypingRawOffset: Int? = null,
    ) {
        val st = _state.value
        val newText = newValue.text
        val spans = engine.highlightMarkdown(newText)
        val stats = engine.textStats(newText, newValue.selection.end.coerceAtLeast(0).toUInt())
        val richBlocks = mapRichBlocks(engine.richDocument(newText))
        var activeStyle = st.activeStyle
        if (syncTypingFromCursor) {
            val offset = (syncTypingRawOffset ?: newValue.selection.start).coerceIn(0, newText.length)
            val snapshot = engine.activeTypingStyleAt(newText, offset.toUInt()).toRichStyle()
            activeTyping.syncFrom(snapshot)
            activeStyle = snapshot
        }
        val isJournal = st.journalsActive || st.activeTab == null
        if (isJournal) {
            val textChanged = newText != st.journalValue.text
            _state.update { cur ->
                cur.copy(
                    journalValue = newValue,
                    journalSpans = spans,
                    journalStats = stats,
                    journalRichBlocks = richBlocks,
                    liveCursor = liveCursor,
                    activeStyle = activeStyle,
                )
            }
            if (textChanged) {
                journalDirty = newText != journalSavedBody || st.journalState?.mood != journalSavedMood
                journalAutosaveJob?.cancel()
                journalAutosaveJob = viewModelScope.launch {
                    delay(1500L)
                    flushActiveJournalNow()
                }
            }
        } else {
            val tab = st.activeTab ?: return
            _state.update { cur ->
                cur.copy(
                    tabs = cur.tabs.map { item ->
                        if (item.id == tab.id) {
                            item.copy(value = newValue, spans = spans, stats = stats, richBlocks = richBlocks)
                        } else {
                            item
                        }
                    },
                    liveCursor = liveCursor,
                    activeStyle = activeStyle,
                )
            }
        }
    }

    fun onJournalTextChanged(next: TextFieldValue) {
        val st = _state.value
        val oldValue = st.journalValue
        val textChanged = next.text != oldValue.text
        var prepared = next
        if (textChanged && st.rawMode) {
            prepared = applyActiveTypingToRawEdit(oldValue.text, oldValue.selection, next, activeTyping.style)
        }
        updateActiveText(
            newValue = prepared,
            liveCursor = if (st.liveCursor != null && !st.rawMode) st.liveCursor else null,
            syncTypingFromCursor = st.rawMode || st.liveCursor == null,
            syncTypingRawOffset = prepared.selection.start,
        )
    }

    fun toggleRawMode() {
        val next = !_state.value.rawMode
        _state.update { it.copy(rawMode = next, liveCursor = null) }
    }

    fun onLiveBlockValueChange(block: RichBlockView, newValue: TextFieldValue) {
        val st = _state.value
        val docText = activeDocumentText(st) ?: return
        if (block.isImage) return
        val transform = block.liveTransform(docText)
        val oldVisible = transform.visibleText
        val newVisible = newValue.text
        val start = block.startUtf16
        val end = block.endUtf16
        var newDoc = docText
        var rawCursorDoc: Int
        var rawSelectionStartDoc: Int
        if (newVisible != oldVisible) {
            val rawEdit = transform.mapVisibleEdit(newVisible) ?: return
            val docStart = (start + rawEdit.start).coerceIn(0, docText.length)
            val docEnd = (start + rawEdit.end).coerceIn(docStart, docText.length)
            val styledInsert = docStart == docEnd &&
                rawEdit.inserted.isNotEmpty() &&
                !rawEdit.inserted.contains('\n') &&
                shouldRouteStyledInsert(docText, docStart, activeTyping.style)
            val edit = if (styledInsert) {
                engine.insertStyledText(
                    docText,
                    docStart.toUInt(),
                    docStart.toUInt(),
                    rawEdit.inserted,
                    activeTyping.style.toFfiStyle(),
                )
            } else {
                engine.applyTextEditPreservingMeta(
                    docText,
                    docStart.toUInt(),
                    docEnd.toUInt(),
                    rawEdit.inserted,
                    null,
                )
            }
            newDoc = edit.text
            rawCursorDoc = edit.cursorUtf16.toInt()
            val selectionLength = (newValue.selection.end - newValue.selection.start).coerceAtLeast(0)
            rawSelectionStartDoc = (rawCursorDoc - selectionLength).coerceAtLeast(0)
        } else {
            rawCursorDoc = start + transform.visibleToRaw(newValue.selection.end)
            rawSelectionStartDoc = start + transform.visibleToRaw(newValue.selection.start)
        }
        val newBlocks = mapRichBlocks(engine.richDocument(newDoc))
        val target = newBlocks.firstOrNull { !it.isImage && rawCursorDoc >= it.startUtf16 && rawCursorDoc <= it.endUtf16 }
            ?: newBlocks.firstOrNull { !it.isImage }
        val liveCursor = if (target != null) {
            val t = target.liveTransform(newDoc)
            val localStart = (rawSelectionStartDoc - target.startUtf16).coerceIn(0, t.rawText.length)
            val localEnd = (rawCursorDoc - target.startUtf16).coerceIn(0, t.rawText.length)
            LiveCursorState(target.startUtf16, t.rawToVisible(localStart), t.rawToVisible(localEnd))
        } else {
            null
        }
        updateActiveText(
            newValue = TextFieldValue(newDoc, TextRange(rawCursorDoc)),
            liveCursor = liveCursor,
            syncTypingFromCursor = true,
            syncTypingRawOffset = rawCursorDoc,
        )
    }

    fun onImageClick(block: RichBlockView) {
        if (block.isImage) {
            _state.update { it.copy(selectedImageStartUtf16 = block.startUtf16) }
        }
    }

    fun dismissImageSettings() {
        _state.update { it.copy(selectedImageStartUtf16 = null) }
    }

    fun updateImage(
        block: RichBlockView,
        width: Int?,
        align: FolioImageAlign,
        xPercent: Int,
        wrap: FolioImageWrap,
    ) {
        commitImageUpdate(block, width, align, xPercent, wrap, keepDialogOpen = true)
    }

    fun moveImageHorizontally(block: RichBlockView, xPercent: Int) {
        commitImageUpdate(block, block.width, block.align, xPercent, FolioImageWrap.SQUARE, keepDialogOpen = false)
    }

    fun resizeImage(block: RichBlockView, widthDp: Int) {
        val clamped = widthDp.coerceAtLeast(120)
        commitImageUpdate(block, clamped, block.align, block.xPercent, FolioImageWrap.SQUARE, keepDialogOpen = false)
    }

    fun removeImage(block: RichBlockView) {
        val st = _state.value
        val docText = activeDocumentText(st) ?: return
        if (!block.isImage) return
        val edit = engine.removeImageAnchor(docText, block.startUtf16.toUInt(), block.endUtf16.toUInt())
        updateActiveText(
            newValue = TextFieldValue(edit.text, TextRange(edit.cursorUtf16.toInt())),
            liveCursor = null,
            syncTypingFromCursor = true,
            syncTypingRawOffset = edit.cursorUtf16.toInt(),
        )
        _state.update { it.copy(selectedImageStartUtf16 = null) }
    }

    private fun commitImageUpdate(
        block: RichBlockView,
        width: Int?,
        align: FolioImageAlign,
        xPercent: Int,
        wrap: FolioImageWrap,
        keepDialogOpen: Boolean,
    ) {
        val st = _state.value
        val docText = activeDocumentText(st) ?: return
        val edit = engine.updateImageAttrs(
            docText,
            block.startUtf16.toUInt(),
            block.endUtf16.toUInt(),
            width?.toUInt(),
            align,
            xPercent.coerceIn(0, 100).toUByte(),
            wrap,
        )
        updateActiveText(
            newValue = TextFieldValue(edit.text, TextRange(edit.endUtf16.toInt())),
            liveCursor = null,
            syncTypingFromCursor = false,
        )
        _state.update {
            it.copy(selectedImageStartUtf16 = if (keepDialogOpen) edit.startUtf16.toInt() else null)
        }
    }

    private fun imageInsertTargetUtf16(st: FolioUiState, docText: String): UInt {
        if (st.rawMode) {
            val end = activeDocumentValue(st)?.selection?.end ?: docText.length
            return end.coerceIn(0, docText.length).toUInt()
        }
        val live = st.liveCursor
        if (live != null) {
            val block = activeRichBlocks(st).firstOrNull { !it.isImage && it.startUtf16 == live.blockStartUtf16 }
            if (block != null) {
                val t = block.liveTransform(docText)
                val local = t.visibleToRaw(live.selectionEnd)
                return (block.startUtf16 + local).coerceIn(0, docText.length).toUInt()
            }
        }
        return docText.length.toUInt()
    }

    fun insertMemoryImage(uri: Uri) {
        val st = _state.value
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    val bytes = app.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: error("Unable to read image")
                    val displayName = queryDisplayName(uri) ?: "memory"
                    val stem = displayName.substringBeforeLast('.', displayName)
                    val notePath = if (st.journalsActive || st.activeTab == null) {
                        st.journalState?.filePath?.takeIf { st.journalState?.exists == true }
                    } else {
                        st.activeTab?.path
                    }
                    val saved = engine.saveMemoryImageBytes(bytes, stem, notePath)
                    val markup = engine.serializeImageTag(
                        saved.markdownSrc,
                        saved.alt,
                        300u,
                        FolioImageAlign.CENTER,
                        50u,
                        FolioImageWrap.SQUARE,
                    )
                    val docText = activeDocumentText(st) ?: ""
                    val target = imageInsertTargetUtf16(st, docText)
                    val edit = engine.insertImageAt(docText, target, markup)
                    edit to saved
                }
            }.onSuccess { (edit, saved) ->
                updateActiveText(
                    newValue = TextFieldValue(edit.text, TextRange(edit.endUtf16.toInt())),
                    liveCursor = null,
                    syncTypingFromCursor = false,
                )
                _state.update { cur ->
                    cur.copy(
                        selectedImageStartUtf16 = null,
                        toastMessage = if (saved.resized) {
                            "Memory image resized to 1920px and added."
                        } else {
                            "Memory image added."
                        },
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Image insert failed") }
            }
        }
    }

    fun applyStylePatch(patch: StylePatch) {
        val st = _state.value
        if (st.rawMode) {
            val value = activeDocumentValue(st) ?: return
            if (value.selection.collapsed) {
                activeTyping.applyPatch(patch)
                _state.update { it.copy(activeStyle = activeTyping.style) }
            } else {
                val edit = engine.applyInlineStyle(
                    value.text,
                    value.selection.start.toUInt(),
                    value.selection.end.toUInt(),
                    patch.toFfiPatch(),
                )
                updateActiveText(
                    newValue = TextFieldValue(edit.text, TextRange(edit.startUtf16.toInt(), edit.endUtf16.toInt())),
                    liveCursor = null,
                    syncTypingFromCursor = true,
                    syncTypingRawOffset = edit.endUtf16.toInt(),
                )
            }
            return
        }
        val live = st.liveCursor
        val block = live?.let { cur ->
            activeRichBlocks(st).firstOrNull { !it.isImage && it.startUtf16 == cur.blockStartUtf16 }
        }
        if (live != null && block != null) {
            val docText = activeDocumentText(st) ?: return
            val transform = block.liveTransform(docText)
            val rawStart = transform.visibleToRaw(live.selectionStart)
            val rawEnd = transform.visibleToRaw(live.selectionEnd)
            if (rawStart == rawEnd) {
                activeTyping.applyPatch(patch)
                _state.update { it.copy(activeStyle = activeTyping.style) }
            } else {
                val docStart = (block.startUtf16 + rawStart).coerceIn(0, docText.length)
                val docEnd = (block.startUtf16 + rawEnd).coerceIn(docStart, docText.length)
                val edit = engine.applyInlineStyle(
                    docText,
                    docStart.toUInt(),
                    docEnd.toUInt(),
                    patch.toFfiPatch(),
                )
                updateLiveRangeSelection(edit.text, 0, edit)
            }
            return
        }
        activeTyping.applyPatch(patch)
        _state.update { it.copy(activeStyle = activeTyping.style) }
    }

    private fun updateLiveRangeSelection(
        newDoc: String,
        blockStartUtf16: Int,
        edit: uniffi.folio_ffi.FolioTextEdit,
    ) {
        val absStart = (blockStartUtf16 + edit.startUtf16.toInt()).coerceIn(0, newDoc.length)
        val absEnd = (blockStartUtf16 + edit.endUtf16.toInt()).coerceIn(absStart, newDoc.length)
        val newBlocks = mapRichBlocks(engine.richDocument(newDoc))
        val target = newBlocks.firstOrNull { !it.isImage && absStart >= it.startUtf16 && absStart <= it.endUtf16 }
            ?: newBlocks.firstOrNull { !it.isImage }
        val liveCursor = target?.let {
            val t = it.liveTransform(newDoc)
            val localStart = (absStart - it.startUtf16).coerceIn(0, t.rawText.length)
            val localEnd = (absEnd - it.startUtf16).coerceIn(localStart, t.rawText.length)
            LiveCursorState(it.startUtf16, t.rawToVisible(localStart), t.rawToVisible(localEnd))
        }
        updateActiveText(
            newValue = TextFieldValue(newDoc, TextRange(absStart, absEnd)),
            liveCursor = liveCursor,
            syncTypingFromCursor = true,
            syncTypingRawOffset = if (absEnd > absStart) absEnd else absStart,
        )
    }

    fun clearSelectionStyle() {
        val st = _state.value
        if (st.rawMode) {
            val value = activeDocumentValue(st) ?: return
            if (value.selection.collapsed) {
                activeTyping.clear()
                _state.update { it.copy(activeStyle = activeTyping.style) }
            } else {
                val edit = engine.clearInlineStyle(
                    value.text,
                    value.selection.start.toUInt(),
                    value.selection.end.toUInt(),
                )
                updateActiveText(
                    newValue = TextFieldValue(edit.text, TextRange(edit.startUtf16.toInt(), edit.endUtf16.toInt())),
                    liveCursor = null,
                    syncTypingFromCursor = true,
                    syncTypingRawOffset = edit.endUtf16.toInt(),
                )
            }
            return
        }
        val live = st.liveCursor
        val block = live?.let { cur ->
            activeRichBlocks(st).firstOrNull { !it.isImage && it.startUtf16 == cur.blockStartUtf16 }
        }
        if (live != null && block != null) {
            val docText = activeDocumentText(st) ?: return
            val transform = block.liveTransform(docText)
            val rawStart = transform.visibleToRaw(live.selectionStart)
            val rawEnd = transform.visibleToRaw(live.selectionEnd)
            if (rawStart == rawEnd) {
                activeTyping.clear()
                _state.update { it.copy(activeStyle = activeTyping.style) }
            } else {
                val docStart = (block.startUtf16 + rawStart).coerceIn(0, docText.length)
                val docEnd = (block.startUtf16 + rawEnd).coerceIn(docStart, docText.length)
                val edit = engine.clearInlineStyle(docText, docStart.toUInt(), docEnd.toUInt())
                updateLiveRangeSelection(edit.text, 0, edit)
            }
            return
        }
        activeTyping.clear()
        _state.update { it.copy(activeStyle = activeTyping.style) }
    }

    fun applyEditorDefaults(
        fontFamily: String? = null,
        fontSize: Float? = null,
        textColor: String? = null,
        clearTextColor: Boolean = false,
        accentColor: String? = null,
        clearAccentColor: Boolean = false,
        highlightColor: String? = null,
        clearHighlightColor: Boolean = false,
    ) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    engine.setEditorDefaults(
                        fontFamily,
                        fontSize,
                        textColor,
                        clearTextColor,
                        accentColor,
                        clearAccentColor,
                        highlightColor,
                        clearHighlightColor,
                    )
                }
            }.onSuccess { cfg ->
                _state.update {
                    it.copy(
                        editorFontFamily = cfg.editorFontFamily,
                        editorFontSize = cfg.editorFontSize,
                        editorTextColor = cfg.editorTextColor,
                        editorAccentColor = cfg.editorAccentColor,
                        defaultHighlightColor = cfg.defaultHighlightColor,
                        toastMessage = "Editor defaults saved.",
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    fun resolveAssetPath(src: String, notePath: String?): String? =
        runCatching { engine.resolveAssetPath(src, notePath) }.getOrNull()

    fun selectJournalMood(score: UByte) {
        val iso = _state.value.selectedDateIso
        if (iso.isEmpty()) return
        viewModelScope.launch {
            val st = _state.value
            val currentJs = st.journalState
            val preparedBody = if (currentJs == null || !currentJs.exists) {
                val created = withContext(Dispatchers.IO) { engine.createDailyJournal(iso) }
                created.body
            } else {
                st.journalValue.text
            }
            val prevMood = currentJs?.mood
            val nextMood: UByte? = if (prevMood == score) null else score
            runCatching {
                withContext(Dispatchers.IO) {
                    val saved = engine.saveJournal(iso, preparedBody, nextMood, true)
                    runCatching {
                        val raw = File(saved.filePath).takeIf { it.isFile }?.readText() ?: preparedBody
                        engine.recordNoteHistory(saved.filePath, raw)
                    }
                    saved
                }
            }.onSuccess { saved ->
                journalSavedBody = preparedBody
                journalSavedMood = saved.mood
                journalDirty = false
                val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(saved.body) }
                val richBlocks = withContext(Dispatchers.IO) {
                    mapRichBlocks(engine.richDocument(saved.body))
                }
                _state.update {
                    it.copy(
                        journalState = saved,
                        journalValue = TextFieldValue(saved.body, it.journalValue.selection),
                        journalSpans = spans,
                        journalRichBlocks = richBlocks,
                    )
                }
                refreshWeekAndSidebar()
                scheduleDebouncedSync()
            }
        }
    }

    fun toggleJournalFavorite(categoryName: String?) {
        viewModelScope.launch {
            val st = _state.value
            val js = if (st.journalState?.exists != true) {
                withContext(Dispatchers.IO) { engine.createDailyJournal(st.selectedDateIso) }
            } else {
                st.journalState
            }
            withContext(Dispatchers.IO) { engine.toggleFavorite(categoryName, js.filePath) }
            val refreshed = withContext(Dispatchers.IO) { engine.loadJournal(st.selectedDateIso) }
            _state.update { it.copy(journalState = refreshed) }
            refreshWeekAndSidebar()
        }
    }

    fun toggleFavPicker() {
        _state.update { it.copy(favPickerOpen = !it.favPickerOpen) }
    }

    private suspend fun flushActiveJournalNow(force: Boolean = false) {
        val st = _state.value
        val js = st.journalState ?: return
        if (!js.exists) return
        val canon = File(js.filePath).canonicalPathOrSelf()
        if (canon in st.lockedDiskPaths) return
        if (!force && !journalDirty) return
        val body = st.journalValue.text
        if (!force && !st.journalExplicitlyKept) {
            val isEmpty = withContext(Dispatchers.IO) {
                engine.isJournalEmpty(st.selectedDateIso, body, js.mood)
            }
            if (isEmpty) return
        }
        runCatching {
            withContext(Dispatchers.IO) {
                val saved = engine.saveJournal(st.selectedDateIso, body, js.mood, true)
                runCatching {
                    val raw = File(saved.filePath).takeIf { it.isFile }?.readText() ?: body
                    engine.recordNoteHistory(saved.filePath, raw)
                }
                saved
            }
        }.onSuccess { saved ->
            journalSavedBody = body
            journalSavedMood = saved.mood
            journalDirty = false
            _state.update { it.copy(journalState = saved) }
            refreshWeekAndSidebar()
            scheduleDebouncedSync()
        }
    }

    fun newScratchNote() {
        val id = nextTabId++
        val title = if (nextScratchNum == 1) "Untitled.md" else "Untitled-$nextScratchNum.md"
        nextScratchNum += 1
        val tab = NoteTabUi(
            id = id,
            path = null,
            contentUri = null,
            title = title,
            value = TextFieldValue(""),
            savedText = "",
            lineEnding = "LF",
            mtimeMs = null,
            spans = emptyList(),
            stats = FolioTextStats(1u, 1u, 0u, 0u, 1u),
            richBlocks = mapRichBlocks(engine.richDocument("")),
        )
        activeTyping.clear()
        history.visit(id)
        _state.update {
            it.copy(
                journalsActive = false,
                tabs = it.tabs + tab,
                activeTabId = id,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
                liveCursor = null,
                selectedImageStartUtf16 = null,
                activeStyle = RichStyle(),
            )
        }
    }

    fun selectTab(tabId: Long) {
        activeTyping.clear()
        history.visit(tabId)
        _state.update {
            it.copy(
                journalsActive = false,
                activeTabId = tabId,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
                liveCursor = null,
                selectedImageStartUtf16 = null,
                activeStyle = RichStyle(),
            )
        }
    }

    fun requestCloseTab(tabId: Long) {
        val tab = _state.value.tabs.firstOrNull { it.id == tabId } ?: return
        if (tab.isDirty) {
            _state.update { it.copy(pendingModal = PendingModalUi.CloseDirtyTab(tabId, tab.title)) }
        } else {
            forceCloseTab(tabId)
        }
    }

    fun forceCloseTab(tabId: Long) {
        history.remove(tabId)
        val remaining = _state.value.tabs.filterNot { it.id == tabId }
        val nextActive = if (_state.value.activeTabId == tabId) remaining.lastOrNull()?.id else _state.value.activeTabId
        _state.update {
            it.copy(
                pendingModal = null,
                tabs = remaining,
                activeTabId = nextActive,
                journalsActive = remaining.isEmpty(),
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
                liveCursor = null,
                selectedImageStartUtf16 = null,
            )
        }
    }

    fun openNotePath(path: String) {
        val canon = File(path).canonicalPathOrSelf()
        val existing = _state.value.tabs.firstOrNull { it.path != null && File(it.path).canonicalPathOrSelf() == canon }
        if (existing != null) {
            selectTab(existing.id)
            return
        }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.readNote(path) }
            }.onSuccess { loaded ->
                openLoadedNote(loaded, contentUri = null)
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Failed to read note") }
            }
        }
    }

    fun openExternalSafUri(uri: Uri) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    val text = app.contentResolver.openInputStream(uri)?.use { input ->
                        val bytes = input.readBytes()
                        bytes.decodeToString(throwOnInvalidSequence = true)
                    } ?: error("Unable to open selected file")
                    val name = queryDisplayName(uri) ?: "external.md"
                    Triple(name, text, if ("\r\n" in text) "CRLF" else "LF")
                }
            }.onSuccess { (name, text, eol) ->
                val normalized = text.replace("\r\n", "\n")
                val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(normalized) }
                val stats = withContext(Dispatchers.IO) { engine.textStats(normalized, 0u) }
                val richBlocks = withContext(Dispatchers.IO) {
                    mapRichBlocks(engine.richDocument(normalized))
                }
                val id = nextTabId++
                val tab = NoteTabUi(
                    id = id,
                    path = null,
                    contentUri = uri,
                    title = name,
                    value = TextFieldValue(normalized, TextRange.Zero),
                    savedText = normalized,
                    lineEnding = eol,
                    mtimeMs = null,
                    spans = spans,
                    stats = stats,
                    richBlocks = richBlocks,
                )
                activeTyping.clear()
                history.visit(id)
                _state.update {
                    it.copy(
                        journalsActive = false,
                        tabs = it.tabs + tab,
                        activeTabId = id,
                        canGoBack = history.canGoBack(),
                        canGoForward = history.canGoForward(),
                        liveCursor = null,
                        selectedImageStartUtf16 = null,
                        activeStyle = RichStyle(),
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "File is not valid UTF-8") }
            }
        }
    }

    private suspend fun openLoadedNote(loaded: FolioLoadedNote, contentUri: Uri?) {
        val canon = File(loaded.path).canonicalPathOrSelf()
        val diskLocked = engine.isNoteLocked(loaded.rawText)
        val effectiveRaw = if (diskLocked) {
            tempUnlockedRaw[canon] ?: "🔒 Locked note"
        } else {
            loaded.rawText
        }
        val nextLocked = if (diskLocked) {
            _state.value.lockedDiskPaths + canon
        } else {
            _state.value.lockedDiskPaths - canon
        }
        val normalized = effectiveRaw.replace("\r\n", "\n")
        val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(normalized) }
        val stats = withContext(Dispatchers.IO) { engine.textStats(normalized, 0u) }
        val richBlocks = withContext(Dispatchers.IO) {
            mapRichBlocks(engine.richDocument(normalized))
        }
        val id = nextTabId++
        val tab = NoteTabUi(
            id = id,
            path = loaded.path,
            contentUri = contentUri,
            title = loaded.title,
            value = TextFieldValue(normalized, TextRange.Zero),
            savedText = normalized,
            lineEnding = loaded.lineEnding,
            mtimeMs = loaded.mtimeMs,
            spans = spans,
            stats = stats,
            richBlocks = richBlocks,
        )
        activeTyping.clear()
        history.visit(id)
        _state.update {
            it.copy(
                journalsActive = false,
                tabs = it.tabs + tab,
                activeTabId = id,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
                liveCursor = null,
                selectedImageStartUtf16 = null,
                activeStyle = RichStyle(),
                lockedDiskPaths = nextLocked,
                lockedNoteError = null,
            )
        }
    }

    fun onActiveTabTextChanged(next: TextFieldValue) {
        val st = _state.value
        val tab = st.activeTab ?: return
        val oldValue = tab.value
        val textChanged = next.text != oldValue.text
        var prepared = next
        if (textChanged && st.rawMode) {
            prepared = applyActiveTypingToRawEdit(oldValue.text, oldValue.selection, next, activeTyping.style)
        }
        updateActiveText(
            newValue = prepared,
            liveCursor = if (st.liveCursor != null && !st.rawMode) st.liveCursor else null,
            syncTypingFromCursor = st.rawMode || st.liveCursor == null,
            syncTypingRawOffset = prepared.selection.start,
        )
    }

    fun saveActiveTab(force: Boolean = false, closeAfter: Boolean = false, targetTabId: Long? = null) {
        val id = targetTabId ?: _state.value.activeTabId ?: return
        val tab = _state.value.tabs.firstOrNull { it.id == id } ?: return
        val exportText = if (tab.lineEnding == "CRLF") {
            tab.value.text.replace("\n", "\r\n")
        } else {
            tab.value.text
        }
        viewModelScope.launch {
            val path = tab.path
            if (path != null) {
                val canon = File(path).canonicalPathOrSelf()
                if (canon in _state.value.lockedDiskPaths) {
                    _state.update { it.copy(toastMessage = "Decrypt note permanently before saving changes.") }
                    return@launch
                }
                runCatching {
                    withContext(Dispatchers.IO) {
                        val res = engine.writeNote(path, exportText, tab.mtimeMs, force)
                        if (res.inSyncFolder && res.isMarkdown) {
                            runCatching { engine.recordNoteHistory(res.path, exportText) }
                        }
                        res
                    }
                }.onSuccess { res ->
                    _state.update { st ->
                        st.copy(tabs = st.tabs.map {
                            if (it.id == id) it.copy(savedText = tab.value.text, mtimeMs = res.mtimeMs) else it
                        })
                    }
                    refreshWeekAndSidebar()
                    refreshActivePropertiesContext()
                    if (res.inSyncFolder) {
                        if (res.isMarkdown) scheduleDebouncedSync()
                        else _state.update {
                            it.copy(toastMessage = "Saved locally; only .md / .markdown files sync to GitHub.")
                        }
                    }
                    if (closeAfter) forceCloseTab(id)
                }.onFailure { err ->
                    if (err is FolioFfiException.ModifiedOnDisk) {
                        _state.update { it.copy(pendingModal = PendingModalUi.OverwriteModified(id, path)) }
                    } else {
                        _state.update { it.copy(toastMessage = err.message ?: "Save failed") }
                    }
                }
            } else if (tab.contentUri != null) {
                runCatching {
                    withContext(Dispatchers.IO) {
                        app.contentResolver.openOutputStream(tab.contentUri, "wt")?.use {
                            it.write(exportText.toByteArray(Charsets.UTF_8))
                        } ?: error("Unable to write to SAF file")
                    }
                }.onSuccess {
                    _state.update { st ->
                        st.copy(tabs = st.tabs.map {
                            if (it.id == id) it.copy(savedText = tab.value.text) else it
                        })
                    }
                    if (closeAfter) forceCloseTab(id)
                }.onFailure { err ->
                    _state.update { it.copy(toastMessage = err.message ?: "Export failed") }
                }
            } else {
                // Scratch note: create inside SyncFolder cleanly so mobile scratch notes persist
                val safeName = tab.title
                runCatching {
                    withContext(Dispatchers.IO) {
                        val created = engine.createRegularNote(null, safeName)
                        val res = engine.writeNote(created.path, exportText, null, true)
                        if (res.inSyncFolder && res.isMarkdown) {
                            runCatching { engine.recordNoteHistory(res.path, exportText) }
                        }
                        res
                    }
                }.onSuccess { res ->
                    _state.update { st ->
                        st.copy(tabs = st.tabs.map {
                            if (it.id == id) {
                                it.copy(
                                    path = res.path,
                                    title = res.title,
                                    savedText = tab.value.text,
                                    mtimeMs = res.mtimeMs,
                                )
                            } else it
                        })
                    }
                    refreshWeekAndSidebar()
                    if (res.inSyncFolder) scheduleDebouncedSync()
                    if (closeAfter) forceCloseTab(id)
                }.onFailure { err ->
                    _state.update { it.copy(toastMessage = err.message ?: "Save failed") }
                }
            }
        }
    }

    fun exportActiveNoteToSafUri(uri: Uri) {
        val tab = _state.value.activeTab
        val raw = if (tab != null) tab.value.text else _state.value.journalValue.text
        val cleanMd = engine.exportNoteMarkdown(raw)
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    app.contentResolver.openOutputStream(uri, "wt")?.use {
                        it.write(cleanMd.toByteArray(Charsets.UTF_8))
                    } ?: error("Cannot write destination URI")
                }
            }.onSuccess {
                _state.update { it.copy(toastMessage = "Exported Markdown file.") }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    fun enhancementsFor(text: String): FolioLiveEnhancements = engine.liveEnhancements(text)

    fun toggleChecklistAt(utf16Offset: Int) {
        val st = _state.value
        val isJournal = st.journalsActive || st.activeTab == null
        val curText = if (isJournal) st.journalValue.text else (st.activeTab?.value?.text ?: return)
        runCatching {
            engine.toggleChecklist(curText, utf16Offset.coerceAtLeast(0).toUInt())
        }.onSuccess { edit ->
            val curSel = edit.cursorUtf16.toInt().coerceIn(0, edit.text.length)
            updateActiveText(
                newValue = TextFieldValue(edit.text, TextRange(curSel)),
                liveCursor = null,
                syncTypingFromCursor = true,
            )
        }
    }

    fun exportActiveHtmlToSafUri(uri: Uri) {
        val st = _state.value
        val tab = st.activeTab
        val raw = if (!st.journalsActive && tab != null) tab.value.text else st.journalValue.text
        val title = if (!st.journalsActive && tab != null) tab.title else st.selectedDateIso.ifEmpty { "Journal" }
        val html = engine.exportNoteHtml(raw, title)
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    app.contentResolver.openOutputStream(uri, "wt")?.use {
                        it.write(html.toByteArray(Charsets.UTF_8))
                    } ?: error("Cannot write HTML URI")
                }
            }.onSuccess {
                _state.update { it.copy(toastMessage = "Exported HTML file.") }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    fun exportWorkspaceZipToSafUri(uri: Uri, activeOnly: Boolean) {
        val st = _state.value
        val notePath = if (activeOnly) {
            if (!st.journalsActive && st.activeTab != null) st.activeTab?.path else st.journalState?.filePath
        } else {
            null
        }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    val bytes = engine.exportWorkspaceZipBytes(notePath)
                    app.contentResolver.openOutputStream(uri, "w")?.use {
                        it.write(bytes)
                    } ?: error("Cannot write ZIP URI")
                }
            }.onSuccess {
                _state.update { it.copy(toastMessage = if (activeOnly) "Exported note ZIP backup." else "Exported full workspace ZIP backup.") }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    fun goBack(): Boolean {
        val prev = history.goBack() ?: return false
        _state.update {
            it.copy(
                journalsActive = false,
                activeTabId = prev,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
            )
        }
        return true
    }

    fun goForward(): Boolean {
        val next = history.goForward() ?: return false
        _state.update {
            it.copy(
                journalsActive = false,
                activeTabId = next,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
            )
        }
        return true
    }

    fun updateSearchQuery(query: String) {
        _state.update { it.copy(searchQuery = query) }
        viewModelScope.launch {
            val snap = withContext(Dispatchers.IO) { engine.scanSidebar(query) }
            _state.update { it.copy(sidebar = snap) }
        }
    }

    fun toggleFavoritesSection() {
        _state.update { it.copy(favoritesExpanded = !it.favoritesExpanded) }
    }

    fun toggleFoldersSection() {
        _state.update { it.copy(foldersExpanded = !it.foldersExpanded) }
    }

    fun startSidebarInlineInput(mode: SidebarInlineMode) {
        _state.update { it.copy(inlineInputMode = mode, inlineInputText = "") }
    }

    fun updateSidebarInlineText(text: String) {
        _state.update { it.copy(inlineInputText = text) }
    }

    fun cancelSidebarInlineInput() {
        _state.update { it.copy(inlineInputMode = null, inlineInputText = "") }
    }

    fun commitSidebarInlineInput() {
        val mode = _state.value.inlineInputMode ?: return
        val input = _state.value.inlineInputText.trim()
        _state.update { it.copy(inlineInputMode = null, inlineInputText = "") }
        if (input.isEmpty()) return
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    when (mode) {
                        SidebarInlineMode.NewCategory -> engine.createFavoriteCategory(input)
                        SidebarInlineMode.NewFolder -> {
                            engine.createFolder(input)
                            Unit
                        }
                        is SidebarInlineMode.NewNoteInFolder -> {
                            val loaded = engine.createRegularNote(mode.folderRel, input)
                            loaded
                        }
                    }
                }
            }.onSuccess { result ->
                if (result is FolioLoadedNote) {
                    openLoadedNote(result, null)
                }
                refreshWeekAndSidebar()
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    fun toggleNoteFavorite(categoryName: String?, notePath: String) {
        viewModelScope.launch {
            withContext(Dispatchers.IO) { engine.toggleFavorite(categoryName, notePath) }
            if (_state.value.selectedDateIso.isNotEmpty()) {
                val j = withContext(Dispatchers.IO) { engine.loadJournal(_state.value.selectedDateIso) }
                _state.update { it.copy(journalState = j) }
            }
            refreshWeekAndSidebar()
        }
    }

    private fun scheduleDebouncedSync() {
        if (_state.value.syncStatus is FolioSyncStatus.NotConnected) return
        _state.update { it.copy(syncStatus = FolioSyncStatus.PendingLocal) }
        debounceSyncJob?.cancel()
        debounceSyncJob = viewModelScope.launch {
            delay(45_000L)
            if (!syncInFlight) {
                syncInFlight = true
                val res = withContext(Dispatchers.IO) {
                    runCatching { engine.syncDebouncedIfDirty(true) }
                }
                syncInFlight = false
                res.onSuccess { report ->
                    if (report != null) applySyncReport(report)
                }.onFailure {
                    FolioSyncWorker.enqueueOfflineFlush(app)
                }
            }
        }
    }

    fun triggerSyncNow() {
        if (_state.value.syncStatus is FolioSyncStatus.NotConnected) {
            openSyncModal()
            return
        }
        if (syncInFlight) return
        viewModelScope.launch {
            flushActiveJournalNow()
            syncInFlight = true
            _state.update { it.copy(syncStatus = FolioSyncStatus.Syncing) }
            val result = withContext(Dispatchers.IO) {
                runCatching { engine.syncNow() }
            }
            syncInFlight = false
            result.fold(
                onSuccess = { applySyncReport(it) },
                onFailure = { err ->
                    _state.update {
                        it.copy(
                            syncStatus = FolioSyncStatus.Error(err.message ?: "Sync failed"),
                            toastMessage = err.message,
                        )
                    }
                },
            )
        }
    }

    fun setCheckUpdatesOnStartup(enabled: Boolean) {
        viewModelScope.launch {
            val updated = withContext(Dispatchers.IO) {
                runCatching { engine.setUpdatePreferences(enabled, null, null) }.getOrNull()
            }
            if (updated != null) {
                _state.update { it.copy(checkUpdatesOnStartup = updated.checkUpdatesOnStartup) }
            } else {
                _state.update { it.copy(toastMessage = "Could not save update setting.") }
            }
        }
    }

    fun checkForUpdates(manual: Boolean = true) {
        if (updateCheckInFlight) {
            if (manual) _state.update { it.copy(toastMessage = "An update check is already running.") }
            return
        }
        if (pendingUpdateApk != null || _state.value.pendingUpdateInstall != null ||
            _state.value.updateStatus is UpdateUiStatus.ReadyToInstall
        ) {
            if (manual) _state.update { it.copy(toastMessage = "An update is already ready to install.") }
            return
        }
        updateCheckInFlight = true
        if (manual) {
            _state.update { it.copy(updateStatus = UpdateUiStatus.Checking, toastMessage = null) }
        }
        viewModelScope.launch {
            val version = _state.value.currentVersion.ifBlank { currentVersionName }
            val result = withContext(Dispatchers.IO) {
                runCatching { engine.checkForUpdate(version) }
            }
            updateCheckInFlight = false
            result.fold(
                onSuccess = { info ->
                    if (info == null) {
                        if (manual) _state.update { it.copy(updateStatus = UpdateUiStatus.UpToDate) }
                    } else {
                        _state.update { it.copy(updateStatus = UpdateUiStatus.Downloading(info.version)) }
                        downloadUpdate(info, manual)
                    }
                },
                onFailure = { err ->
                    if (manual) {
                        _state.update {
                            it.copy(updateStatus = UpdateUiStatus.Error(err.message ?: "Update check failed"))
                        }
                    }
                },
            )
        }
    }

    private fun downloadUpdate(info: FolioUpdateInfo, manual: Boolean) {
        viewModelScope.launch {
            val destDir = File(app.cacheDir, "updates").apply { mkdirs() }
            val result = withContext(Dispatchers.IO) {
                runCatching { engine.downloadUpdate(info, destDir.absolutePath) }
            }
            result.fold(
                onSuccess = { downloaded ->
                    pendingUpdateApk = PendingUpdateInstall(downloaded.path, downloaded.version, 0L)
                    _state.update {
                        it.copy(updateStatus = UpdateUiStatus.ReadyToInstall(downloaded.version))
                    }
                    maybePromptPendingUpdateInstall()
                },
                onFailure = { err ->
                    pendingUpdateApk = null
                    if (manual) {
                        _state.update {
                            it.copy(updateStatus = UpdateUiStatus.Error(err.message ?: "Update download failed"))
                        }
                    } else {
                        _state.update { it.copy(updateStatus = UpdateUiStatus.Idle) }
                    }
                },
            )
        }
    }

    private fun startPendingInstallLoop() {
        viewModelScope.launch {
            while (isActive) {
                delay(1000L)
                maybePromptPendingUpdateInstall()
            }
        }
    }

    private fun maybePromptPendingUpdateInstall() {
        val pending = pendingUpdateApk ?: return
        val st = _state.value
        if (st.pendingUpdateInstall != null) return
        val blockedDialog = st.settingsOpen ||
            st.pendingModal != null ||
            st.noteLockDialogOpen ||
            st.propertiesSheetOpen ||
            st.selectedImageStartUtf16 != null
        val hasUnsaved = journalDirty || st.tabs.any { it.isDirty }
        if (!canInstallUpdate(
                appLocked = st.appLocked,
                hasUnsavedEdits = hasUnsaved,
                hasBlockingDialog = blockedDialog,
            )
        ) {
            return
        }
        updateRequestCounter += 1
        _state.update {
            it.copy(pendingUpdateInstall = pending.copy(requestId = updateRequestCounter))
        }
    }

    fun retryPendingUpdateInstall() {
        val existing = _state.value.pendingUpdateInstall
        if (existing != null) {
            updateRequestCounter += 1
            _state.update {
                it.copy(pendingUpdateInstall = existing.copy(requestId = updateRequestCounter))
            }
        } else {
            maybePromptPendingUpdateInstall()
        }
    }

    fun onUpdateInstallLaunched() {
        pendingUpdateApk = null
        _state.update {
            it.copy(pendingUpdateInstall = null, updateStatus = UpdateUiStatus.Idle)
        }
    }

    fun onUpdateInstallLaunchFailed(message: String) {
        pendingUpdateApk = null
        _state.update {
            it.copy(
                pendingUpdateInstall = null,
                updateStatus = UpdateUiStatus.Error(message),
                toastMessage = message,
            )
        }
    }

    fun openSettings(category: SettingsCategory = SettingsCategory.APPEARANCE) {
        _state.update { it.copy(settingsOpen = true, settingsCategory = category) }
        if (_state.value.syncModal == null) {
            loadSyncModalSnapshot()
        }
    }

    fun setSettingsCategory(category: SettingsCategory) {
        _state.update { it.copy(settingsCategory = category) }
        if (category == SettingsCategory.SYNC_BACKUP && _state.value.syncModal == null) {
            loadSyncModalSnapshot()
        }
    }

    fun closeSettings() {
        _state.update { it.copy(settingsOpen = false, syncModal = null) }
    }

    fun openSyncModal() {
        openSettings(SettingsCategory.SYNC_BACKUP)
    }

    private fun loadSyncModalSnapshot() {
        viewModelScope.launch {
            val cfg = withContext(Dispatchers.IO) { engine.config() }
            val isConnected = cfg.githubUsername != null && withContext(Dispatchers.IO) { engine.hasStoredToken() }
            _state.update {
                it.copy(
                    syncModal = SyncModalUi(
                        isConnected = isConnected,
                        username = cfg.githubUsername,
                        repoName = cfg.repoName,
                        syncFolderPath = cfg.syncFolderPath,
                        patInput = "",
                        discoveredOwner = null,
                        accessibleRepos = emptyList(),
                        authMode = cfg.authMode,
                        busy = false,
                        errorMessage = null,
                    )
                )
            }
        }
    }

    fun closeSyncModal() {
        closeSettings()
    }

    fun updateSyncModal(transform: (SyncModalUi) -> SyncModalUi) {
        _state.update { st -> st.syncModal?.let { st.copy(syncModal = transform(it)) } ?: st }
    }

    fun discoverReposWithPat() {
        val modal = _state.value.syncModal ?: return
        val pat = modal.patInput.trim()
        if (pat.isEmpty()) {
            updateSyncModal { it.copy(errorMessage = "Enter a Personal Access Token first.") }
            return
        }
        updateSyncModal { it.copy(busy = true, errorMessage = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.listPrivateRepos(pat) }
            }.onSuccess { discovery ->
                updateSyncModal { cur ->
                    val repos = discovery.repoNames
                    val updatedRepo = if (repos.isNotEmpty() && repos.none { it.equals(cur.repoName.trim(), ignoreCase = true) }) {
                        repos.first()
                    } else {
                        cur.repoName
                    }
                    cur.copy(
                        busy = false,
                        discoveredOwner = discovery.owner,
                        accessibleRepos = repos,
                        repoName = updatedRepo,
                        errorMessage = null,
                    )
                }
                val msg = if (discovery.repoNames.isEmpty()) {
                    "No existing private repos found for @${discovery.owner}; connecting will create one."
                } else {
                    "Found ${discovery.repoNames.size} private repo(s) for @${discovery.owner}."
                }
                _state.update { it.copy(toastMessage = msg) }
            }.onFailure { err ->
                updateSyncModal { it.copy(busy = false, errorMessage = err.message) }
            }
        }
    }

    fun selectDiscoveredRepo(repoName: String) {
        updateSyncModal { it.copy(repoName = repoName, errorMessage = null) }
    }

    fun connectWithPat() {
        val modal = _state.value.syncModal ?: return
        if (modal.patInput.trim().isEmpty()) {
            updateSyncModal { it.copy(errorMessage = "Enter or paste your GitHub Personal Access Token.") }
            return
        }
        updateSyncModal { it.copy(busy = true, errorMessage = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.connectWithPat(modal.patInput, modal.repoName) }
            }.onSuccess { acc ->
                onConnectedAccount(acc.username, acc.repoName, acc.authMode)
            }.onFailure { err ->
                updateSyncModal { it.copy(busy = false, errorMessage = err.message) }
            }
        }
    }

    private suspend fun onConnectedAccount(username: String, repoName: String, mode: FolioAuthMode) {
        updateSyncModal {
            it.copy(
                isConnected = true,
                username = username,
                repoName = repoName,
                authMode = mode,
                patInput = "",
                discoveredOwner = null,
                accessibleRepos = emptyList(),
                busy = false,
                errorMessage = null,
            )
        }
        _state.update {
            it.copy(
                syncStatus = FolioSyncStatus.Synced,
                githubUsername = username,
            )
        }
        refreshWeekAndSidebar()
        reloadJournalForDate(_state.value.selectedDateIso)
    }

    fun disconnectGitHub() {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.disconnect() }
            }.onSuccess {
                updateSyncModal {
                    it.copy(
                        isConnected = false,
                        username = null,
                        authMode = null,
                        errorMessage = null,
                    )
                }
                _state.update {
                    it.copy(
                        syncStatus = FolioSyncStatus.NotConnected,
                        githubUsername = null,
                    )
                }
            }.onFailure { err ->
                updateSyncModal { it.copy(errorMessage = err.message) }
            }
        }
    }

    private fun queryDisplayName(uri: Uri): String? {
        return app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }
    }

    private suspend fun sanitizeLoadedJournal(
        journal: FolioJournalState,
        existingLocked: Set<String>,
    ): Pair<FolioJournalState, Set<String>> {
        if (!journal.exists) return journal to existingLocked
        val file = File(journal.filePath)
        val canon = file.canonicalPathOrSelf()
        val raw = withContext(Dispatchers.IO) { runCatching { file.readText() }.getOrNull() }.orEmpty()
        val diskLocked = engine.isNoteLocked(raw)
        if (!diskLocked) {
            return journal to (existingLocked - canon)
        }
        val body = tempUnlockedRaw[canon]?.let { plain ->
            val parts = plain.split("\n---\n", limit = 2)
            val withoutFrontmatter = if (plain.startsWith("---\n") && parts.size == 2) parts[1] else plain
            withoutFrontmatter
        } ?: "🔒 Locked journal"
        return journal.copy(body = body) to (existingLocked + canon)
    }

    fun onAppBackgrounded() {
        backgroundedAtMs = System.currentTimeMillis()
    }

    fun checkIdleLockOnResume() {
        val bgAt = backgroundedAtMs ?: return
        backgroundedAtMs = null
        val st = _state.value
        val mins = st.appLockStatus.idleLockMinutes.toLong()
        if (st.appLockStatus.enabled && st.appLockStatus.hasPin && mins > 0L) {
            if (System.currentTimeMillis() - bgAt >= mins * 60_000L) {
                lockAppNow()
            }
        }
    }

    fun saveAppLockPin(pin: String, idleMinutes: UInt, allowBio: Boolean) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.setAppLockPin(pin, idleMinutes, allowBio) }
            }.onSuccess { status ->
                _state.update {
                    it.copy(
                        appLockStatus = status,
                        appLockError = null,
                        toastMessage = "App Lock PIN enabled.",
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Failed to set PIN") }
            }
        }
    }

    fun updateAppLockSettings(enabled: Boolean, idleMinutes: UInt, allowBio: Boolean) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.updateAppLockSettings(enabled, idleMinutes, allowBio) }
            }.onSuccess { status ->
                _state.update { it.copy(appLockStatus = status) }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "Failed to update lock settings") }
            }
        }
    }

    fun clearAppLockPin() {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.clearAppLockPin() }
            }.onSuccess { status ->
                _state.update {
                    it.copy(
                        appLockStatus = status,
                        appLocked = false,
                        appLockError = null,
                        toastMessage = "App Lock PIN removed.",
                    )
                }
            }
        }
    }

    fun lockAppNow() {
        tempUnlockedRaw.clear()
        _state.update {
            it.copy(
                appLocked = it.appLockStatus.hasPin,
                settingsOpen = false,
                noteLockDialogOpen = false,
                appLockError = null,
                tempUnlockedPaths = emptySet(),
            )
        }
    }

    fun verifyAppLockPin(pin: String) {
        viewModelScope.launch {
            val ok = withContext(Dispatchers.IO) { engine.verifyAppLockPin(pin) }
            _state.update {
                if (ok) it.copy(appLocked = false, appLockError = null)
                else it.copy(appLockError = "Incorrect PIN")
            }
        }
    }

    fun unlockAppWithBiometrics() {
        _state.update { it.copy(appLocked = false, appLockError = null) }
    }

    fun openNoteLockDialog() {
        val st = _state.value
        val isJournal = st.journalsActive || st.activeTab == null
        viewModelScope.launch {
            if (isJournal) {
                if (st.journalState?.exists != true && st.selectedDateIso.isNotEmpty()) {
                    val created = runCatching {
                        withContext(Dispatchers.IO) { engine.createDailyJournal(st.selectedDateIso) }
                    }.getOrElse { err ->
                        _state.update { it.copy(toastMessage = err.message ?: "Failed to create journal.") }
                        return@launch
                    }
                    val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(created.body) }
                    val stats = withContext(Dispatchers.IO) { engine.textStats(created.body, created.body.length.toUInt()) }
                    val blocks = withContext(Dispatchers.IO) { mapRichBlocks(engine.richDocument(created.body)) }
                    journalSavedBody = created.body
                    journalSavedMood = created.mood
                    journalDirty = false
                    _state.update {
                        it.copy(
                            journalState = created,
                            journalValue = TextFieldValue(created.body, TextRange(created.body.length)),
                            journalSpans = spans,
                            journalStats = stats,
                            journalRichBlocks = blocks,
                        )
                    }
                    refreshWeekAndSidebar()
                }
            } else {
                val tab = st.activeTab
                if (tab != null && tab.path == null) {
                    val exportText = if (tab.lineEnding == "CRLF") {
                        tab.value.text.replace("\n", "\r\n")
                    } else {
                        tab.value.text
                    }
                    val res = runCatching {
                        withContext(Dispatchers.IO) {
                            val created = engine.createRegularNote(null, tab.title)
                            engine.writeNote(created.path, exportText, null, true)
                        }
                    }.getOrElse { err ->
                        _state.update { it.copy(toastMessage = err.message ?: "Failed to save note before locking.") }
                        return@launch
                    }
                    _state.update { cur ->
                        cur.copy(tabs = cur.tabs.map {
                            if (it.id == tab.id) {
                                it.copy(
                                    path = res.path,
                                    title = res.title,
                                    savedText = tab.value.text,
                                    mtimeMs = res.mtimeMs,
                                )
                            } else it
                        })
                    }
                    refreshWeekAndSidebar()
                }
            }
            _state.update { it.copy(noteLockDialogOpen = true, propertiesSheetOpen = false) }
        }
    }

    fun closeNoteLockDialog() {
        _state.update { it.copy(noteLockDialogOpen = false) }
    }

    fun lockActiveNote(passphrase: String) {
        val st = _state.value
        val path = st.activeCanonicalPath ?: run {
            _state.update { it.copy(noteLockDialogOpen = false, toastMessage = "Save note before encrypting.") }
            return
        }
        val isJournal = st.journalsActive || st.activeTab == null
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    if (isJournal) flushActiveJournalNow(force = true)
                    else {
                        val tab = st.activeTab
                        if (tab != null && tab.isDirty) {
                            engine.writeNote(path, tab.value.text, tab.mtimeMs, true)
                        }
                    }
                    engine.lockNoteAtPath(path, passphrase)
                }
            }.onSuccess {
                tempUnlockedRaw.remove(path)
                val nextLocked = _state.value.lockedDiskPaths + path
                _state.update {
                    it.copy(
                        noteLockDialogOpen = false,
                        lockedDiskPaths = nextLocked,
                        tempUnlockedPaths = it.tempUnlockedPaths - path,
                        lockedNoteError = null,
                        toastMessage = "Note encrypted and locked.",
                    )
                }
                if (isJournal) {
                    reloadJournalForDate(_state.value.selectedDateIso)
                } else {
                    val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown("🔒 Locked note") }
                    val stats = withContext(Dispatchers.IO) { engine.textStats("🔒 Locked note", 0u) }
                    val blocks = withContext(Dispatchers.IO) { mapRichBlocks(engine.richDocument("🔒 Locked note")) }
                    _state.update { cur ->
                        cur.copy(
                            tabs = cur.tabs.map { tab ->
                                if (tab.path?.let { File(it).canonicalPathOrSelf() } == path) {
                                    tab.copy(
                                        value = TextFieldValue("🔒 Locked note"),
                                        savedText = "🔒 Locked note",
                                        spans = spans,
                                        stats = stats,
                                        richBlocks = blocks,
                                    )
                                } else tab
                            },
                        )
                    }
                    refreshWeekAndSidebar()
                }
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(noteLockDialogOpen = false, toastMessage = err.message ?: "Encryption failed") }
            }
        }
    }

    fun unlockActiveNote(passphrase: String, permanent: Boolean) {
        val st = _state.value
        val path = st.activeCanonicalPath ?: return
        val isJournal = st.journalsActive || st.activeTab == null
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    if (permanent) {
                        engine.unlockNoteAtPath(path, passphrase)
                    } else {
                        val raw = File(path).readText()
                        engine.unlockNoteMarkdown(raw, passphrase)
                    }
                }
            }.onSuccess { plain ->
                if (permanent) {
                    tempUnlockedRaw.remove(path)
                } else {
                    tempUnlockedRaw[path] = plain
                }
                val nextLocked = if (permanent) _state.value.lockedDiskPaths - path else _state.value.lockedDiskPaths
                val nextTemp = if (permanent) _state.value.tempUnlockedPaths - path else _state.value.tempUnlockedPaths + path
                _state.update {
                    it.copy(
                        lockedDiskPaths = nextLocked,
                        tempUnlockedPaths = nextTemp,
                        lockedNoteError = null,
                        toastMessage = if (permanent) "Note decrypted permanently." else null,
                    )
                }
                if (isJournal) {
                    reloadJournalForDate(_state.value.selectedDateIso)
                } else {
                    val normalized = plain.replace("\r\n", "\n")
                    val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(normalized) }
                    val stats = withContext(Dispatchers.IO) { engine.textStats(normalized, 0u) }
                    val blocks = withContext(Dispatchers.IO) { mapRichBlocks(engine.richDocument(normalized)) }
                    _state.update { cur ->
                        cur.copy(
                            tabs = cur.tabs.map { tab ->
                                if (tab.path?.let { File(it).canonicalPathOrSelf() } == path) {
                                    tab.copy(
                                        value = TextFieldValue(normalized, TextRange.Zero),
                                        savedText = normalized,
                                        spans = spans,
                                        stats = stats,
                                        richBlocks = blocks,
                                    )
                                } else tab
                            },
                        )
                    }
                    if (permanent) {
                        refreshWeekAndSidebar()
                        scheduleDebouncedSync()
                    }
                }
            }.onFailure {
                _state.update { it.copy(lockedNoteError = "Incorrect passphrase") }
            }
        }
    }

    fun relockActiveTempNote() {
        val st = _state.value
        val path = st.activeCanonicalPath ?: return
        val isJournal = st.journalsActive || st.activeTab == null
        tempUnlockedRaw.remove(path)
        _state.update {
            it.copy(
                propertiesSheetOpen = false,
                tempUnlockedPaths = it.tempUnlockedPaths - path,
                lockedNoteError = null,
                toastMessage = "Locked note view again.",
            )
        }
        viewModelScope.launch {
            if (isJournal) {
                reloadJournalForDate(_state.value.selectedDateIso)
            } else {
                _state.update { cur ->
                    cur.copy(
                        tabs = cur.tabs.map { tab ->
                            if (tab.path?.let { File(it).canonicalPathOrSelf() } == path) {
                                tab.copy(
                                    value = TextFieldValue("🔒 Locked note"),
                                    savedText = "🔒 Locked note",
                                    spans = emptyList(),
                                    richBlocks = emptyList(),
                                )
                            } else tab
                        },
                    )
                }
            }
        }
    }

    private fun File.canonicalPathOrSelf(): String = runCatching { canonicalPath }.getOrDefault(absolutePath)
}
