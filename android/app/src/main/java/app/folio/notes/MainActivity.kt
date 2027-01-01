package app.folio.notes

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import app.folio.notes.sync.FolioReminderWorker
import app.folio.notes.ui.FolioViewModel
import app.folio.notes.ui.PendingModalUi
import app.folio.notes.ui.components.AppLockOverlay
import app.folio.notes.ui.components.AppLockSettingsDialog
import app.folio.notes.ui.components.JournalPane
import app.folio.notes.ui.components.LiveMarkdownEditor
import app.folio.notes.ui.components.LockedNoteUnlockCard
import app.folio.notes.ui.components.MarkdownEditorPane
import app.folio.notes.ui.components.MemoryGalleryScreen
import app.folio.notes.ui.components.MemoryImageSettingsDialog
import app.folio.notes.ui.components.MoodInsightsDialog
import app.folio.notes.ui.components.NoteListScreen
import app.folio.notes.ui.components.NoteLockDialog
import app.folio.notes.ui.components.NotePropertiesSheet
import app.folio.notes.ui.components.PendingConfirmDialog
import app.folio.notes.ui.components.RichFormatToolbar
import app.folio.notes.ui.components.SidebarDrawerContent
import app.folio.notes.ui.components.StatusBar
import app.folio.notes.ui.components.SyncModalDialog
import app.folio.notes.ui.components.ToastBanner
import app.folio.notes.ui.components.TopTabBar
import app.folio.notes.ui.relativeDisplayPath
import app.folio.notes.ui.theme.FolioMaterialTheme
import app.folio.notes.ui.theme.FolioPalette
import kotlinx.coroutines.launch
import uniffi.folio_ffi.FolioTextStats

class MainActivity : ComponentActivity() {
    private var reminderRouteSignal by mutableStateOf<Pair<String?, String?>?>(null)
    private var activeVm: FolioViewModel? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        captureReminderRoute(intent)
        val app = application as FolioApplication
        setContent {
            val loadedEngine = app.engine
            if (loadedEngine == null) {
                StartupErrorScreen(
                    error = app.startupError
                        ?: "Native Rust backend (libfolio_ffi.so) is missing in this APK.",
                )
            } else {
                val vm: FolioViewModel = viewModel()
                activeVm = vm
                val vmState by vm.state.collectAsState()
                LaunchedEffect(vmState.appLockStatus.enabled, vmState.activeCanonicalPath, vmState.lockedDiskPaths) {
                    val protect = vmState.appLockStatus.enabled || vmState.isActiveLockedOnDisk
                    if (protect) {
                        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
                    } else {
                        window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
                    }
                }
                LaunchedEffect(reminderRouteSignal) {
                    reminderRouteSignal?.let { (path, jDate) ->
                        vm.handleReminderTarget(path, jDate)
                        reminderRouteSignal = null
                    }
                }
                FolioAppScreen(viewModel = vm)
            }
        }
    }

    override fun onPause() {
        super.onPause()
        activeVm?.onAppBackgrounded()
    }

    override fun onResume() {
        super.onResume()
        activeVm?.checkIdleLockOnResume()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        captureReminderRoute(intent)
    }

    private fun captureReminderRoute(intent: Intent?) {
        val p = intent?.getStringExtra(FolioReminderWorker.EXTRA_REMINDER_PATH)
        val d = intent?.getStringExtra(FolioReminderWorker.EXTRA_REMINDER_JOURNAL_DATE)
        if (!p.isNullOrBlank() || !d.isNullOrBlank()) {
            reminderRouteSignal = p to d
        }
    }
}

@Composable
private fun StartupErrorScreen(error: String) {
    val palette = FolioPalette.dark()
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bgCanvas)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(24.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.Start,
    ) {
        Text(
            text = "FOLIO could not initialize",
            color = palette.statusError,
            fontSize = 18.sp,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = "$error\n\nMake sure libfolio_ffi.so is packaged (install the Release APK from GitHub Releases or build jniLibs via cargo-ndk).",
            color = palette.textSecondary,
            fontSize = 13.sp,
            modifier = Modifier.padding(top = 12.dp),
        )
    }
}

@Composable
fun FolioAppScreen(viewModel: FolioViewModel) {
    val state by viewModel.state.collectAsState()
    val palette = if (state.darkMode) FolioPalette.dark() else FolioPalette.light()
    val drawerState = rememberDrawerState(initialValue = DrawerValue.Closed)
    val scope = rememberCoroutineScope()

    val openSafLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) viewModel.openExternalSafUri(uri)
    }

    val exportSafLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("text/markdown"),
    ) { uri ->
        if (uri != null) viewModel.exportActiveNoteToSafUri(uri)
    }

    val exportHtmlLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("text/html"),
    ) { uri ->
        if (uri != null) viewModel.exportActiveHtmlToSafUri(uri)
    }

    val exportZipNoteLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/zip"),
    ) { uri ->
        if (uri != null) viewModel.exportWorkspaceZipToSafUri(uri, activeOnly = true)
    }

    val exportZipWorkspaceLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/zip"),
    ) { uri ->
        if (uri != null) viewModel.exportWorkspaceZipToSafUri(uri, activeOnly = false)
    }

    val imagePickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) viewModel.insertMemoryImage(uri)
    }

    BackHandler(enabled = drawerState.isOpen || state.listViewOpen || state.canGoBack || !state.journalsActive) {
        when {
            drawerState.isOpen -> scope.launch { drawerState.close() }
            state.listViewOpen -> viewModel.toggleListView(false)
            viewModel.goBack() -> Unit
            !state.journalsActive -> viewModel.openJournalsView()
        }
    }

    FolioMaterialTheme(palette = palette) {
        ModalNavigationDrawer(
            drawerState = drawerState,
            drawerContent = {
                SidebarDrawerContent(
                    palette = palette,
                    sidebar = state.sidebar,
                    facets = state.facets,
                    trashCount = state.trashItems.size,
                    trashActive = state.listViewOpen && state.listTrashMode,
                    appLockEnabled = state.appLockStatus.enabled,
                    syncFolderPath = state.syncFolderPath,
                    githubUsername = state.githubUsername,
                    syncStatus = state.syncStatus,
                    journalsActive = state.journalsActive,
                    activeNotePath = state.activeTab?.path,
                    searchQuery = state.searchQuery,
                    favoritesExpanded = state.favoritesExpanded,
                    foldersExpanded = state.foldersExpanded,
                    canGoBack = state.canGoBack,
                    canGoForward = state.canGoForward,
                    inlineMode = state.inlineInputMode,
                    inlineText = state.inlineInputText,
                    onCollapse = { scope.launch { drawerState.close() } },
                    onBack = { viewModel.goBack() },
                    onForward = { viewModel.goForward() },
                    onSearchChange = { viewModel.updateSearchQuery(it) },
                    onOpenSyncModal = {
                        scope.launch { drawerState.close() }
                        viewModel.openSyncModal()
                    },
                    onOpenJournals = {
                        scope.launch { drawerState.close() }
                        viewModel.toggleListView(false)
                        viewModel.openJournalsView()
                    },
                    onSelectListScope = { listScope ->
                        scope.launch { drawerState.close() }
                        viewModel.setListScope(listScope)
                        viewModel.toggleListView(true)
                    },
                    onOpenTrash = {
                        scope.launch { drawerState.close() }
                        viewModel.openTrashList()
                    },
                    onOpenInsights = {
                        scope.launch { drawerState.close() }
                        viewModel.openMoodInsights()
                    },
                    onOpenMemories = {
                        scope.launch { drawerState.close() }
                        viewModel.openMemoryGallery()
                    },
                    onExportWorkspaceZip = {
                        scope.launch { drawerState.close() }
                        exportZipWorkspaceLauncher.launch("folio-backup-${java.time.LocalDate.now()}.zip")
                    },
                    onOpenAppLock = {
                        scope.launch { drawerState.close() }
                        viewModel.openAppLockDialog()
                    },
                    onToggleFavorites = { viewModel.toggleFavoritesSection() },
                    onToggleFolders = { viewModel.toggleFoldersSection() },
                    onOpenNote = { path ->
                        scope.launch { drawerState.close() }
                        viewModel.openNotePath(path)
                    },
                    onToggleFavoriteInCat = { cat, path -> viewModel.toggleNoteFavorite(cat, path) },
                    onStartInline = { viewModel.startSidebarInlineInput(it) },
                    onInlineTextChange = { viewModel.updateSidebarInlineText(it) },
                    onCommitInline = { viewModel.commitSidebarInlineInput() },
                    onCancelInline = { viewModel.cancelSidebarInlineInput() },
                )
            },
        ) {
            val activeTab = state.activeTab
            Scaffold(
                containerColor = palette.bgCanvas,
                contentWindowInsets = WindowInsets(0, 0, 0, 0),
                floatingActionButton = {
                    if (!state.journalsActive && activeTab != null && activeTab.isDirty) {
                        FloatingActionButton(
                            onClick = { viewModel.saveActiveTab() },
                            shape = RoundedCornerShape(16.dp),
                            containerColor = palette.accentPrimary,
                            contentColor = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                            modifier = Modifier.padding(bottom = 28.dp),
                        ) {
                            Icon(Icons.Rounded.Save, contentDescription = "Save note")
                        }
                    }
                },
            ) { innerPadding ->
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(palette.bgChrome)
                        .padding(innerPadding)
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .imePadding(),
                ) {
                    TopTabBar(
                        palette = palette,
                        tabs = state.tabs,
                        activeTabId = state.activeTabId,
                        journalsActive = state.journalsActive,
                        syncStatus = state.syncStatus,
                        onToggleSidebar = {
                            scope.launch {
                                if (drawerState.isOpen) drawerState.close() else drawerState.open()
                            }
                        },
                        onToggleListView = { viewModel.toggleListView() },
                        onOpenProperties = { viewModel.togglePropertiesSheet(true) },
                        onOpenJournals = {
                            viewModel.toggleListView(false)
                            viewModel.openJournalsView()
                        },
                        onSelectTab = {
                            viewModel.toggleListView(false)
                            viewModel.selectTab(it)
                        },
                        onCloseTab = { viewModel.requestCloseTab(it) },
                        onNewNote = {
                            viewModel.toggleListView(false)
                            viewModel.newScratchNote()
                        },
                        onOpenSyncModal = { viewModel.openSyncModal() },
                        onToggleTheme = { viewModel.toggleTheme() },
                        onOpenExternalSaf = { openSafLauncher.launch(arrayOf("text/markdown", "text/plain", "*/*")) },
                        onSaveActive = { viewModel.saveActiveTab() },
                        onExportSaf = {
                            val suggested = state.activeTab?.title ?: "journal-${state.selectedDateIso}.md"
                            exportSafLauncher.launch(suggested)
                        },
                        onSyncNow = { viewModel.triggerSyncNow() },
                    )

                    state.toastMessage?.let { msg ->
                        ToastBanner(message = msg, palette = palette, onDismiss = { viewModel.dismissToast() })
                    }

                    val dueRem = state.reminders.firstOrNull { it.isDue && it.id !in state.dismissedReminderIds }
                    if (dueRem != null) {
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            shape = RoundedCornerShape(10.dp),
                            color = palette.bgTabActive,
                            border = BorderStroke(1.dp, palette.accentPrimary),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = "⏰ ${dueRem.title} (${dueRem.dueAtIso})",
                                    color = palette.textPrimary,
                                    style = MaterialTheme.typography.labelMedium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                TextButton(onClick = { viewModel.openReminderTarget(dueRem) }) {
                                    Text("Open", color = palette.accentPrimary)
                                }
                                if (dueRem.targetPath != null) {
                                    TextButton(onClick = { viewModel.snoozeReminder(dueRem) }) {
                                        Text("+15m", color = palette.textSecondary)
                                    }
                                }
                                TextButton(onClick = { viewModel.dismissReminder(dueRem.id) }) {
                                    Text("×", color = Color(0xFFEF4444))
                                }
                            }
                        }
                    }

                    val editorVisible = if (state.listViewOpen || state.galleryOpen || state.showLockedNoteCard) {
                        false
                    } else if (state.journalsActive || activeTab == null) {
                        state.journalState?.exists == true
                    } else {
                        true
                    }
                    if (editorVisible) {
                        RichFormatToolbar(
                            palette = palette,
                            activeStyle = state.activeStyle,
                            rawMode = state.rawMode,
                            defaultFontFamily = state.editorFontFamily,
                            defaultFontSize = state.editorFontSize,
                            defaultTextColor = state.editorTextColor,
                            defaultAccentColor = state.editorAccentColor,
                            onApplyPatch = { viewModel.applyStylePatch(it) },
                            onClearStyle = { viewModel.clearSelectionStyle() },
                            onInsertImage = { imagePickerLauncher.launch("image/*") },
                            onToggleRawMode = { viewModel.toggleRawMode() },
                            onSetDefaultFont = { viewModel.applyEditorDefaults(fontFamily = it) },
                            onSetDefaultSize = { viewModel.applyEditorDefaults(fontSize = it) },
                            onSetDefaultTextColor = {
                                viewModel.applyEditorDefaults(textColor = it, clearTextColor = it == null)
                            },
                            onSetDefaultAccentColor = {
                                viewModel.applyEditorDefaults(accentColor = it, clearAccentColor = it == null)
                            },
                        )
                    }

                    Box(modifier = Modifier.weight(1f)) {
                        if (state.galleryOpen) {
                            MemoryGalleryScreen(
                                palette = palette,
                                items = state.galleryItems,
                                filter = state.galleryFilter,
                                lightboxIndex = state.lightboxIndex,
                                onBack = { viewModel.closeMemoryGallery() },
                                onFilterChange = { viewModel.updateGalleryFilter(it) },
                                onOpenLightbox = { viewModel.openLightbox(it) },
                                onCloseLightbox = { viewModel.closeLightbox() },
                                onStepLightbox = { viewModel.stepLightbox(it) },
                                onOpenParent = { viewModel.openGalleryParent(it) },
                            )
                        } else if (state.listViewOpen) {
                            NoteListScreen(
                                palette = palette,
                                scope = state.listScope,
                                trashMode = state.listTrashMode,
                                trashItems = state.trashItems,
                                sort = state.listSort,
                                searchQuery = state.listSearchQuery,
                                cards = state.noteCards,
                                heatmap = state.heatmap,
                                selectedDateIso = state.selectedDateIso,
                                onBackToEditor = { viewModel.toggleListView(false) },
                                onNewNote = {
                                    viewModel.toggleListView(false)
                                    viewModel.newScratchNote()
                                },
                                onSelectScope = { viewModel.setListScope(it) },
                                onCycleSort = { viewModel.cycleListSort() },
                                onSearchChange = { viewModel.updateListSearch(it) },
                                onPrevMonth = { viewModel.shiftHeatmapMonth(-1) },
                                onNextMonth = { viewModel.shiftHeatmapMonth(1) },
                                onSelectHeatmapDate = { viewModel.openHeatmapDate(it) },
                                onOpenCard = { viewModel.openCardFromList(it) },
                                onRestoreTrash = { viewModel.restoreTrashItem(it) },
                                onDeleteTrashForever = { viewModel.deleteTrashForever(it) },
                                onEmptyTrash = { viewModel.emptyTrash() },
                                onOpenInsights = { viewModel.openMoodInsights() },
                            )
                        } else if (state.showLockedNoteCard) {
                            val lockedTitle = if (state.journalsActive || activeTab == null) {
                                state.journalState?.heading ?: "Locked Journal"
                            } else {
                                activeTab.title
                            }
                            LockedNoteUnlockCard(
                                palette = palette,
                                title = lockedTitle,
                                errorMessage = state.lockedNoteError,
                                onUnlockTemp = { viewModel.unlockActiveNote(it, permanent = false) },
                                onDecryptPermanent = { viewModel.unlockActiveNote(it, permanent = true) },
                            )
                        } else if (state.journalsActive || activeTab == null) {
                            JournalPane(
                                palette = palette,
                                selectedDateIso = state.selectedDateIso,
                                weekDays = state.weekDays,
                                journalState = state.journalState,
                                journalValue = state.journalValue,
                                journalSpans = state.journalSpans,
                                rawMode = state.rawMode,
                                journalRichBlocks = state.journalRichBlocks,
                                liveCursor = state.liveCursor,
                                defaultFontSize = state.editorFontSize,
                                defaultFontFamily = state.editorFontFamily,
                                favoriteCategories = state.sidebar.favoriteCategories,
                                favPickerOpen = state.favPickerOpen,
                                onPrevWeek = { viewModel.shiftWeek(-1) },
                                onNextWeek = { viewModel.shiftWeek(1) },
                                onSelectDate = { viewModel.selectJournalDate(it) },
                                onJumpToday = { viewModel.jumpToToday() },
                                onCreateJournal = { viewModel.createDailyJournal() },
                                onSelectMood = { viewModel.selectJournalMood(it) },
                                onToggleFavoriteDefault = { viewModel.toggleJournalFavorite(null) },
                                onToggleFavPicker = { viewModel.toggleFavPicker() },
                                onToggleFavoriteCategory = { viewModel.toggleJournalFavorite(it) },
                                onJournalTextChange = { viewModel.onJournalTextChanged(it) },
                                onLiveBlockValueChange = { block, value -> viewModel.onLiveBlockValueChange(block, value) },
                                onImageClick = { viewModel.onImageClick(it) },
                                onImageDragX = { block, x -> viewModel.moveImageHorizontally(block, x) },
                                onImageResize = { block, w -> viewModel.resizeImage(block, w) },
                                onImageRemove = { block -> viewModel.removeImage(block) },
                                resolveAssetPath = { src ->
                                    viewModel.resolveAssetPath(
                                        src,
                                        state.journalState?.filePath?.takeIf { state.journalState?.exists == true },
                                    )
                                },
                                liveEnhancements = viewModel.enhancementsFor(state.journalValue.text),
                                onToggleChecklist = { viewModel.toggleChecklistAt(it) },
                            )
                        } else if (state.rawMode) {
                            MarkdownEditorPane(
                                palette = palette,
                                value = activeTab.value,
                                spans = activeTab.spans,
                                placeholder = "Write Markdown…",
                                onValueChange = { viewModel.onActiveTabTextChanged(it) },
                            )
                        } else {
                            LiveMarkdownEditor(
                                palette = palette,
                                rawText = activeTab.value.text,
                                blocks = activeTab.richBlocks,
                                liveCursor = state.liveCursor,
                                defaultFontSize = state.editorFontSize,
                                defaultFontFamily = state.editorFontFamily,
                                notePath = activeTab.path,
                                placeholder = "Write Markdown…",
                                modifier = Modifier.fillMaxSize(),
                                onBlockValueChange = { block, value -> viewModel.onLiveBlockValueChange(block, value) },
                                onImageClick = { viewModel.onImageClick(it) },
                                onImageDragX = { block, x -> viewModel.moveImageHorizontally(block, x) },
                                onImageResize = { block, w -> viewModel.resizeImage(block, w) },
                                onImageRemove = { block -> viewModel.removeImage(block) },
                                resolveAssetPath = { src -> viewModel.resolveAssetPath(src, activeTab.path) },
                                enhancements = viewModel.enhancementsFor(activeTab.value.text),
                                onToggleChecklist = { viewModel.toggleChecklistAt(it) },
                            )
                        }
                    }

                    val (rawPath, isDirty, eol, stats) = if (!state.journalsActive && activeTab != null) {
                        Tuple4(activeTab.path ?: activeTab.title, activeTab.isDirty, activeTab.lineEnding, activeTab.stats)
                    } else {
                        val js = state.journalState
                        Tuple4(
                            js?.filePath ?: "journals/${state.selectedDateIso}.md",
                            false,
                            "LF",
                            state.journalStats,
                        )
                    }

                    StatusBar(
                        palette = palette,
                        pathLabel = relativeDisplayPath(rawPath, state.syncFolderPath),
                        isDirty = isDirty,
                        lineEnding = eol,
                        stats = stats,
                        syncStatus = state.syncStatus,
                        onClickSync = { viewModel.openSyncModal() },
                    )
                }
            }
        }

        state.pendingModal?.let { modal ->
            PendingConfirmDialog(
                modal = modal,
                palette = palette,
                onConfirmPositive = {
                    when (modal) {
                        is PendingModalUi.EmptyJournalPrompt -> viewModel.confirmEmptyJournalSave()
                        is PendingModalUi.CloseDirtyTab -> {
                            viewModel.dismissPendingModal()
                            viewModel.saveActiveTab(force = false, closeAfter = true, targetTabId = modal.tabId)
                        }
                        is PendingModalUi.OverwriteModified -> {
                            viewModel.dismissPendingModal()
                            viewModel.saveActiveTab(force = true, closeAfter = false, targetTabId = modal.tabId)
                        }
                    }
                },
                onConfirmNegative = {
                    when (modal) {
                        is PendingModalUi.EmptyJournalPrompt -> viewModel.confirmEmptyJournalDiscard()
                        is PendingModalUi.CloseDirtyTab -> viewModel.forceCloseTab(modal.tabId)
                        is PendingModalUi.OverwriteModified -> viewModel.dismissPendingModal()
                    }
                },
                onDismiss = { viewModel.dismissPendingModal() },
            )
        }

        state.syncModal?.let { syncModal ->
            SyncModalDialog(
                modal = syncModal,
                palette = palette,
                onUpdate = { viewModel.updateSyncModal(it) },
                onDiscoverRepos = { viewModel.discoverReposWithPat() },
                onSelectRepo = { viewModel.selectDiscoveredRepo(it) },
                onConnectPat = { viewModel.connectWithPat() },
                onSyncNow = { viewModel.triggerSyncNow() },
                onDisconnect = { viewModel.disconnectGitHub() },
                onDismiss = { viewModel.closeSyncModal() },
            )
        }

        val imageTab = state.activeTab
        val activeImageBlocks = if (!state.journalsActive && imageTab != null) {
            imageTab.richBlocks
        } else {
            state.journalRichBlocks
        }
        val selectedImage = state.selectedImageStartUtf16?.let { start ->
            activeImageBlocks.firstOrNull { it.isImage && it.startUtf16 == start }
        }
        if (selectedImage != null) {
            MemoryImageSettingsDialog(
                palette = palette,
                block = selectedImage,
                onUpdate = { width, align, xPercent, wrap ->
                    viewModel.updateImage(selectedImage, width, align, xPercent, wrap)
                },
                onDismiss = { viewModel.dismissImageSettings() },
            )
        }

        if (state.propertiesSheetOpen) {
            val propTab = state.activeTab
            val isJournalActive = state.journalsActive || propTab == null
            val propTitle = if (isJournalActive) {
                state.journalState?.heading ?: "Daily Journal"
            } else {
                propTab?.title ?: "Untitled.md"
            }
            val propPath = if (isJournalActive) {
                state.journalState?.filePath ?: "journals/${state.selectedDateIso}.md"
            } else {
                propTab?.path ?: propTab?.title ?: "Unsaved scratch"
            }
            val propStats = if (isJournalActive) state.journalStats else (propTab?.stats ?: FolioTextStats(1u, 1u, 0u, 0u, 1u))
            val propMeta = viewModel.activeNoteMetadata(state)
            val propCats = if (isJournalActive) {
                state.journalState?.favoritedCategories.orEmpty()
            } else {
                val p = propTab?.path
                if (p != null) {
                    state.sidebar.favoriteCategories.filter { cat -> cat.notes.any { it == p } }.map { it.name }
                } else {
                    emptyList()
                }
            }
            val canMoveToTrash = if (isJournalActive) {
                state.journalState?.exists == true
            } else {
                propTab?.path != null
            }
            NotePropertiesSheet(
                palette = palette,
                title = propTitle,
                pathLabel = relativeDisplayPath(propPath, state.syncFolderPath),
                stats = propStats,
                metadata = propMeta,
                activeCategories = propCats,
                allCategories = state.sidebar.favoriteCategories,
                rawMode = state.rawMode,
                canMoveToTrash = canMoveToTrash,
                isLockedOnDisk = state.isActiveLockedOnDisk,
                isTempUnlocked = state.isActiveTempUnlocked,
                relations = state.noteRelations,
                revisions = state.noteHistory,
                selectedRevisionId = state.selectedRevisionId,
                diffHunks = state.diffHunks,
                onPatchMetadata = { viewModel.patchActiveNoteMetadata(it) },
                onToggleFavoriteCategory = { viewModel.toggleActiveNoteFavoriteCategory(it) },
                onToggleRawMode = { viewModel.toggleRawMode() },
                onMoveToTrash = { viewModel.moveActiveNoteToTrash() },
                onOpenLinkedPath = { viewModel.openLinkedPathFromSheet(it) },
                onSelectRevision = { viewModel.selectHistoryRevision(it) },
                onRestoreRevision = { viewModel.restoreHistoryRevision(it) },
                onExportMarkdown = {
                    val stem = propTitle.removeSuffix(".md").ifEmpty { "note" }
                    exportSafLauncher.launch("$stem.md")
                },
                onExportHtml = {
                    val stem = propTitle.removeSuffix(".md").ifEmpty { "note" }
                    exportHtmlLauncher.launch("$stem.html")
                },
                onExportZip = {
                    val stem = propTitle.removeSuffix(".md").ifEmpty { "note" }
                    exportZipNoteLauncher.launch("$stem.zip")
                },
                onRequestLockNote = { viewModel.openNoteLockDialog() },
                onRelockTempNote = { viewModel.relockActiveTempNote() },
                onDismiss = { viewModel.togglePropertiesSheet(false) },
            )
        }

        val ctx = LocalContext.current
        val notifLauncher = rememberLauncherForActivityResult(
            contract = ActivityResultContracts.RequestPermission(),
        ) { }
        if (state.insightsOpen && state.moodInsights != null) {
            MoodInsightsDialog(
                palette = palette,
                windowDays = state.insightsWindowDays,
                insights = state.moodInsights!!,
                dailyReminder = state.dailyReminder,
                onSelectWindow = { viewModel.openMoodInsights(it) },
                onOpenNoteRel = { viewModel.openNoteFromInsightRel(it) },
                onToggleDailyReminder = {
                    if (!state.dailyReminder.enabled && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        val granted = ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
                        if (!granted) notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                    viewModel.toggleDailyJournalReminder()
                },
                onCycleReminderHour = { viewModel.cycleDailyReminderHour() },
                onDismiss = { viewModel.closeMoodInsights() },
            )
        }

        if (state.appLockDialogOpen) {
            AppLockSettingsDialog(
                palette = palette,
                status = state.appLockStatus,
                onSavePin = { pin, idleMins, allowBio -> viewModel.saveAppLockPin(pin, idleMins, allowBio) },
                onUpdateSettings = { enabled, idleMins, allowBio -> viewModel.updateAppLockSettings(enabled, idleMins, allowBio) },
                onLockNow = { viewModel.lockAppNow() },
                onClearPin = { viewModel.clearAppLockPin() },
                onDismiss = { viewModel.closeAppLockDialog() },
            )
        }

        if (state.noteLockDialogOpen) {
            NoteLockDialog(
                palette = palette,
                onEncrypt = { viewModel.lockActiveNote(it) },
                onDismiss = { viewModel.closeNoteLockDialog() },
            )
        }

        if (state.appLocked) {
            AppLockOverlay(
                palette = palette,
                allowBiometric = state.appLockStatus.allowBiometric,
                errorMessage = state.appLockError,
                onVerifyPin = { viewModel.verifyAppLockPin(it) },
                onBiometricUnlocked = { viewModel.unlockAppWithBiometrics() },
            )
        }
    }
}

private data class Tuple4(
    val path: String,
    val dirty: Boolean,
    val eol: String,
    val stats: FolioTextStats,
)
