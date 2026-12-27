package app.folio.notes.ui

import android.app.Application
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.folio.notes.FolioApplication
import app.folio.notes.sync.FolioSyncWorker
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
import uniffi.folio_ffi.FolioAuthMode
import uniffi.folio_ffi.FolioDeviceLoginStep
import uniffi.folio_ffi.FolioEngine
import uniffi.folio_ffi.FolioFavoriteCategory
import uniffi.folio_ffi.FolioFfiException
import uniffi.folio_ffi.FolioHighlightSpan
import uniffi.folio_ffi.FolioJournalState
import uniffi.folio_ffi.FolioLoadedNote
import uniffi.folio_ffi.FolioSidebarSnapshot
import uniffi.folio_ffi.FolioSyncReport
import uniffi.folio_ffi.FolioSyncStatus
import uniffi.folio_ffi.FolioTextStats
import uniffi.folio_ffi.FolioWeekDay
import java.io.File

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
    val clientId: String,
    val usePatTab: Boolean,
    val patInput: String,
    val userCode: String?,
    val verificationUri: String?,
    val deviceCode: String?,
    val authMode: FolioAuthMode?,
    val busy: Boolean,
    val errorMessage: String?,
)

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
) {
    val activeTab: NoteTabUi? get() = tabs.firstOrNull { it.id == activeTabId }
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
    private var devicePollJob: Job? = null
    private var syncInFlight = false
    private var journalDirty = false
    private var journalSavedBody = ""
    private var journalSavedMood: UByte? = null

    init {
        viewModelScope.launch {
            val today = withContext(Dispatchers.IO) { engine.todayIso() }
            val cfg = withContext(Dispatchers.IO) { engine.config() }
            val initStatus = withContext(Dispatchers.IO) { engine.initialSyncStatus() }
            val weekDays = withContext(Dispatchers.IO) { engine.weekDays(today) }
            val journal = withContext(Dispatchers.IO) { engine.loadJournal(today) }
            val sidebar = withContext(Dispatchers.IO) { engine.scanSidebar("") }
            val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(journal.body) }
            val stats = withContext(Dispatchers.IO) {
                engine.textStats(journal.body, journal.body.length.toUInt())
            }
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
                    sidebar = sidebar,
                    syncStatus = initStatus,
                    syncFolderPath = cfg.syncFolderPath,
                    githubUsername = cfg.githubUsername,
                )
            }
            if (initStatus !is FolioSyncStatus.NotConnected) {
                runLaunchPull()
            }
            startPeriodicSyncLoop()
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
        val anchor = _state.value.weekAnchorIso.ifEmpty { engine.todayIso() }
        val q = _state.value.searchQuery
        val (days, sidebar) = withContext(Dispatchers.IO) {
            engine.weekDays(anchor) to engine.scanSidebar(q)
        }
        _state.update { it.copy(weekDays = days, sidebar = sidebar) }
    }

    private suspend fun reloadJournalForDate(isoDate: String, weekAnchor: String = _state.value.weekAnchorIso) {
        val journal = withContext(Dispatchers.IO) { engine.loadJournal(isoDate) }
        val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(journal.body) }
        val stats = withContext(Dispatchers.IO) {
            engine.textStats(journal.body, journal.body.length.toUInt())
        }
        journalSavedBody = journal.body
        journalSavedMood = journal.mood
        journalDirty = false
        _state.update {
            it.copy(
                selectedDateIso = isoDate,
                weekAnchorIso = weekAnchor,
                journalState = journal,
                journalValue = TextFieldValue(journal.body, TextRange(journal.body.length)),
                journalSpans = spans,
                journalStats = stats,
                journalExplicitlyKept = false,
                favPickerOpen = false,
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
        _state.update { it.copy(journalsActive = true, favPickerOpen = false) }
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
                journalSavedBody = created.body
                journalSavedMood = created.mood
                journalDirty = false
                _state.update {
                    it.copy(
                        journalState = created,
                        journalValue = TextFieldValue(created.body, TextRange(created.body.length)),
                        journalSpans = spans,
                        journalStats = stats,
                    )
                }
                refreshWeekAndSidebar()
                scheduleDebouncedSync()
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message) }
            }
        }
    }

    fun onJournalTextChanged(next: TextFieldValue) {
        val textChanged = next.text != _state.value.journalValue.text
        _state.update { it.copy(journalValue = next) }
        viewModelScope.launch {
            val spans = if (textChanged) {
                withContext(Dispatchers.IO) { engine.highlightMarkdown(next.text) }
            } else {
                _state.value.journalSpans
            }
            val stats = withContext(Dispatchers.IO) {
                engine.textStats(next.text, next.selection.end.toUInt())
            }
            _state.update { it.copy(journalSpans = spans, journalStats = stats) }
        }
        if (textChanged) {
            journalDirty = next.text != journalSavedBody || _state.value.journalState?.mood != journalSavedMood
            journalAutosaveJob?.cancel()
            journalAutosaveJob = viewModelScope.launch {
                delay(1500L)
                flushActiveJournalNow()
            }
        }
    }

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
                withContext(Dispatchers.IO) { engine.saveJournal(iso, preparedBody, nextMood, true) }
            }.onSuccess { saved ->
                journalSavedBody = preparedBody
                journalSavedMood = saved.mood
                journalDirty = false
                val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(saved.body) }
                _state.update {
                    it.copy(
                        journalState = saved,
                        journalValue = TextFieldValue(saved.body, it.journalValue.selection),
                        journalSpans = spans,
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
        if (!force && !journalDirty) return
        val body = st.journalValue.text
        if (!force && !st.journalExplicitlyKept) {
            val isEmpty = withContext(Dispatchers.IO) {
                engine.isJournalEmpty(st.selectedDateIso, body, js.mood)
            }
            if (isEmpty) return
        }
        runCatching {
            withContext(Dispatchers.IO) { engine.saveJournal(st.selectedDateIso, body, js.mood, true) }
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
        )
        history.visit(id)
        _state.update {
            it.copy(
                journalsActive = false,
                tabs = it.tabs + tab,
                activeTabId = id,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
            )
        }
    }

    fun selectTab(tabId: Long) {
        history.visit(tabId)
        _state.update {
            it.copy(
                journalsActive = false,
                activeTabId = tabId,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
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
                )
                history.visit(id)
                _state.update {
                    it.copy(
                        journalsActive = false,
                        tabs = it.tabs + tab,
                        activeTabId = id,
                        canGoBack = history.canGoBack(),
                        canGoForward = history.canGoForward(),
                    )
                }
            }.onFailure { err ->
                _state.update { it.copy(toastMessage = err.message ?: "File is not valid UTF-8") }
            }
        }
    }

    private suspend fun openLoadedNote(loaded: FolioLoadedNote, contentUri: Uri?) {
        val normalized = loaded.rawText.replace("\r\n", "\n")
        val spans = withContext(Dispatchers.IO) { engine.highlightMarkdown(normalized) }
        val stats = withContext(Dispatchers.IO) { engine.textStats(normalized, 0u) }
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
        )
        history.visit(id)
        _state.update {
            it.copy(
                journalsActive = false,
                tabs = it.tabs + tab,
                activeTabId = id,
                canGoBack = history.canGoBack(),
                canGoForward = history.canGoForward(),
            )
        }
    }

    fun onActiveTabTextChanged(next: TextFieldValue) {
        val tab = _state.value.activeTab ?: return
        val textChanged = next.text != tab.value.text
        _state.update { st ->
            st.copy(tabs = st.tabs.map { if (it.id == tab.id) it.copy(value = next) else it })
        }
        viewModelScope.launch {
            val spans = if (textChanged) {
                withContext(Dispatchers.IO) { engine.highlightMarkdown(next.text) }
            } else {
                tab.spans
            }
            val stats = withContext(Dispatchers.IO) {
                engine.textStats(next.text, next.selection.end.toUInt())
            }
            _state.update { st ->
                st.copy(tabs = st.tabs.map {
                    if (it.id == tab.id) it.copy(spans = spans, stats = stats) else it
                })
            }
        }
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
                runCatching {
                    withContext(Dispatchers.IO) {
                        engine.writeNote(path, exportText, tab.mtimeMs, force)
                    }
                }.onSuccess { res ->
                    _state.update { st ->
                        st.copy(tabs = st.tabs.map {
                            if (it.id == id) it.copy(savedText = tab.value.text, mtimeMs = res.mtimeMs) else it
                        })
                    }
                    refreshWeekAndSidebar()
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
        val content = if (tab != null) tab.value.text else _state.value.journalValue.text
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    app.contentResolver.openOutputStream(uri, "wt")?.use {
                        it.write(content.toByteArray(Charsets.UTF_8))
                    } ?: error("Cannot write destination URI")
                }
            }.onSuccess {
                _state.update { it.copy(toastMessage = "Exported Markdown file.") }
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

    fun openSyncModal() {
        viewModelScope.launch {
            val cfg = withContext(Dispatchers.IO) { engine.config() }
            val defaultCid = withContext(Dispatchers.IO) { engine.defaultOauthClientId() } ?: ""
            val clientId = cfg.oauthClientId ?: defaultCid
            val isConnected = cfg.githubUsername != null && withContext(Dispatchers.IO) { engine.hasStoredToken() }
            _state.update {
                it.copy(
                    syncModal = SyncModalUi(
                        isConnected = isConnected,
                        username = cfg.githubUsername,
                        repoName = cfg.repoName,
                        syncFolderPath = cfg.syncFolderPath,
                        clientId = clientId,
                        usePatTab = clientId.isBlank(),
                        patInput = "",
                        userCode = null,
                        verificationUri = null,
                        deviceCode = null,
                        authMode = cfg.authMode,
                        busy = false,
                        errorMessage = null,
                    )
                )
            }
        }
    }

    fun closeSyncModal() {
        devicePollJob?.cancel()
        _state.update { it.copy(syncModal = null) }
    }

    fun updateSyncModal(transform: (SyncModalUi) -> SyncModalUi) {
        _state.update { st -> st.syncModal?.let { st.copy(syncModal = transform(it)) } ?: st }
    }

    fun startOAuthDeviceLogin() {
        val modal = _state.value.syncModal ?: return
        updateSyncModal { it.copy(busy = true, errorMessage = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { engine.startDeviceLogin(modal.clientId) }
            }.onSuccess { prompt ->
                updateSyncModal {
                    it.copy(
                        busy = false,
                        userCode = prompt.userCode,
                        verificationUri = prompt.verificationUri,
                        deviceCode = prompt.deviceCode,
                    )
                }
                startDevicePollingLoop(modal.clientId, prompt.deviceCode, modal.repoName, prompt.intervalSecs.toLong())
            }.onFailure { err ->
                updateSyncModal { it.copy(busy = false, errorMessage = err.message) }
            }
        }
    }

    private fun startDevicePollingLoop(clientId: String, deviceCode: String, repoName: String, initialSecs: Long) {
        devicePollJob?.cancel()
        devicePollJob = viewModelScope.launch {
            var intervalSecs = initialSecs.coerceAtLeast(5L)
            while (isActive && _state.value.syncModal != null) {
                delay(intervalSecs * 1000L)
                val step = runCatching {
                    withContext(Dispatchers.IO) {
                        engine.pollAndConnectDeviceLogin(clientId, deviceCode, repoName)
                    }
                }.getOrElse { err ->
                    updateSyncModal { it.copy(errorMessage = err.message) }
                    return@launch
                }
                when (step) {
                    is FolioDeviceLoginStep.Pending -> Unit
                    is FolioDeviceLoginStep.SlowDown -> intervalSecs += 5L
                    is FolioDeviceLoginStep.Expired -> {
                        updateSyncModal { it.copy(deviceCode = null, userCode = null, errorMessage = "Device code expired; try again.") }
                        return@launch
                    }
                    is FolioDeviceLoginStep.AccessDenied -> {
                        updateSyncModal { it.copy(deviceCode = null, userCode = null, errorMessage = "Authorization denied on GitHub.") }
                        return@launch
                    }
                    is FolioDeviceLoginStep.Connected -> {
                        onConnectedAccount(step.account.username, step.account.repoName, step.account.authMode)
                        return@launch
                    }
                }
            }
        }
    }

    fun connectWithPat() {
        val modal = _state.value.syncModal ?: return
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
                deviceCode = null,
                userCode = null,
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

    private fun File.canonicalPathOrSelf(): String = runCatching { canonicalPath }.getOrDefault(absolutePath)
}
