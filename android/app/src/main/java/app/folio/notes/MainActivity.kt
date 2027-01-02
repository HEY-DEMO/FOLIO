package app.folio.notes

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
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
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.lifecycle.viewmodel.compose.viewModel
import app.folio.notes.sync.FolioReminderWorker
import app.folio.notes.ui.FolioViewModel
import app.folio.notes.ui.PendingModalUi
import app.folio.notes.ui.components.AppLockOverlay
import app.folio.notes.ui.components.JournalPane
import app.folio.notes.ui.components.LiveMarkdownEditor
import app.folio.notes.ui.components.LockedNoteUnlockCard
import app.folio.notes.ui.components.MarkdownEditorPane
import app.folio.notes.ui.components.MemoryGalleryScreen
import app.folio.notes.ui.components.galleryShareMimeType
import app.folio.notes.ui.components.MemoryImageSettingsDialog
import app.folio.notes.ui.components.MoodInsightsScreen
import app.folio.notes.ui.components.NoteListScreen
import app.folio.notes.ui.components.NotePropertiesSheet
import app.folio.notes.ui.components.PendingConfirmDialog
import app.folio.notes.ui.components.RichFormatToolbar
import app.folio.notes.ui.components.SettingsCategory
import app.folio.notes.ui.components.SettingsModalSheet
import app.folio.notes.ui.components.SidebarDrawerContent
import app.folio.notes.ui.components.ToastBanner
import app.folio.notes.ui.components.TopTabBar
import app.folio.notes.ui.navigation.FolioBottomNavBar
import app.folio.notes.ui.navigation.FolioNavigationRail
import app.folio.notes.ui.navigation.OpenTabsBottomSheet
import app.folio.notes.ui.navigation.PrimaryDestination
import app.folio.notes.ui.navigation.resolveDestination
import app.folio.notes.ui.navigation.shouldShowBottomNav
import app.folio.notes.ui.relativeDisplayPath
import app.folio.notes.ui.theme.FolioMaterialTheme
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioMemoryGalleryItem
import uniffi.folio_ffi.FolioNoteListScope
import kotlinx.coroutines.launch
import uniffi.folio_ffi.FolioTextStats
import java.io.File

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
    var tabsSheetOpen by remember { mutableStateOf(false) }
    val ctx = LocalContext.current
    val notifLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { }
    val installPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult(),
    ) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && ctx.packageManager.canRequestPackageInstalls()) {
            viewModel.retryPendingUpdateInstall()
        } else {
            viewModel.onUpdateInstallLaunchFailed("Allow installs from FOLIO, then check for updates again.")
        }
    }
    LaunchedEffect(state.pendingUpdateInstall, state.appLocked) {
        val pending = state.pendingUpdateInstall ?: return@LaunchedEffect
        if (state.appLocked) return@LaunchedEffect
        val apkFile = File(pending.apkPath)
        if (!apkFile.isFile) {
            viewModel.onUpdateInstallLaunchFailed("The downloaded update file is missing.")
            return@LaunchedEffect
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !ctx.packageManager.canRequestPackageInstalls()) {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${ctx.packageName}"),
            )
            runCatching { installPermissionLauncher.launch(intent) }.onFailure { err ->
                viewModel.onUpdateInstallLaunchFailed(err.message ?: "Could not open install permission settings.")
            }
            return@LaunchedEffect
        }
        runCatching {
            val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.fileprovider", apkFile)
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            ctx.startActivity(intent)
        }.onSuccess {
            viewModel.onUpdateInstallLaunched()
        }.onFailure { err ->
            viewModel.onUpdateInstallLaunchFailed(err.message ?: "Could not open the Android installer.")
        }
    }
    val configuration = LocalConfiguration.current
    val isTabletRail = configuration.screenWidthDp >= 600
    val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    val activeDestination = resolveDestination(
        journalsActive = state.journalsActive,
        listViewOpen = state.listViewOpen,
        galleryOpen = state.galleryOpen,
        insightsOpen = state.insightsOpen,
    )
    val selectPrimaryDestination: (PrimaryDestination) -> Unit = { dest ->
        when (dest) {
            PrimaryDestination.JOURNALS -> {
                viewModel.closeMemoryGallery()
                viewModel.closeMoodInsights()
                viewModel.toggleListView(false)
                viewModel.openJournalsView()
            }
            PrimaryDestination.NOTES -> {
                viewModel.closeMemoryGallery()
                viewModel.closeMoodInsights()
                viewModel.setListScope(FolioNoteListScope.AllNotes)
                viewModel.toggleListView(true)
            }
            PrimaryDestination.MEMORIES -> {
                viewModel.closeMoodInsights()
                viewModel.toggleListView(false)
                viewModel.openMemoryGallery()
            }
            PrimaryDestination.INSIGHTS -> {
                viewModel.closeMemoryGallery()
                viewModel.toggleListView(false)
                viewModel.openMoodInsights()
            }
        }
    }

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

    var pendingGallerySaveItem by remember { mutableStateOf<FolioMemoryGalleryItem?>(null) }
    val saveGalleryImageLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("image/*"),
    ) { uri ->
        val srcPath = pendingGallerySaveItem?.imagePath
        pendingGallerySaveItem = null
        if (uri != null && srcPath != null) {
            val saved = runCatching {
                val src = java.io.File(srcPath)
                context.contentResolver.openOutputStream(uri)?.use { out ->
                    src.inputStream().use { input -> input.copyTo(out) }
                }
            }.isSuccess
            android.widget.Toast.makeText(
                context,
                if (saved) "Saved image to device." else "Could not save image.",
                android.widget.Toast.LENGTH_SHORT,
            ).show()
        }
    }

    BackHandler(
        enabled = drawerState.isOpen ||
            activeDestination != PrimaryDestination.JOURNALS ||
            state.canGoBack ||
            !state.journalsActive,
    ) {
        when {
            drawerState.isOpen -> scope.launch { drawerState.close() }
            state.insightsOpen -> viewModel.closeMoodInsights()
            state.galleryOpen -> viewModel.closeMemoryGallery()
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
                    onOpenSettings = {
                        scope.launch { drawerState.close() }
                        viewModel.openSettings(SettingsCategory.SYNC_BACKUP)
                    },
                    onSelectListScope = { listScope ->
                        scope.launch { drawerState.close() }
                        viewModel.closeMemoryGallery()
                        viewModel.closeMoodInsights()
                        viewModel.setListScope(listScope)
                        viewModel.toggleListView(true)
                    },
                    onOpenTrash = {
                        scope.launch { drawerState.close() }
                        viewModel.closeMemoryGallery()
                        viewModel.closeMoodInsights()
                        viewModel.openTrashList()
                    },
                    onToggleFavorites = { viewModel.toggleFavoritesSection() },
                    onToggleFolders = { viewModel.toggleFoldersSection() },
                    onOpenNote = { path ->
                        scope.launch { drawerState.close() }
                        viewModel.closeMemoryGallery()
                        viewModel.closeMoodInsights()
                        viewModel.toggleListView(false)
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
                Row(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(palette.bgChrome)
                        .padding(innerPadding)
                        .statusBarsPadding()
                        .navigationBarsPadding()
                        .imePadding(),
                ) {
                    if (isTabletRail && !state.appLocked) {
                        FolioNavigationRail(
                            palette = palette,
                            currentDestination = activeDestination,
                            onSelectDestination = selectPrimaryDestination,
                        )
                    }

                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .background(palette.bgCanvas),
                    ) {
                        val wordCount = if (!state.journalsActive && activeTab != null) {
                            activeTab.stats.words.toInt()
                        } else {
                            state.journalStats.words.toInt()
                        }
                        val destTitle = when (activeDestination) {
                            PrimaryDestination.NOTES -> "Notes"
                            PrimaryDestination.MEMORIES -> "Memories"
                            PrimaryDestination.INSIGHTS -> "Insights"
                            PrimaryDestination.JOURNALS -> if (state.journalsActive || activeTab == null) {
                                "Daily Journal"
                            } else {
                                activeTab.title
                            }
                        }
                        val subtitle = when (activeDestination) {
                            PrimaryDestination.NOTES -> "${state.noteCards.size} notes"
                            PrimaryDestination.MEMORIES -> "${state.galleryItems.size} photos"
                            PrimaryDestination.INSIGHTS -> "Mood analytics"
                            PrimaryDestination.JOURNALS -> if (state.journalsActive || activeTab == null) {
                                "${state.selectedDateIso} · $wordCount words"
                            } else {
                                val dirtyLabel = if (activeTab.isDirty) " · Unsaved" else ""
                                "$wordCount words$dirtyLabel"
                            }
                        }

                        TopTabBar(
                            palette = palette,
                            destinationTitle = destTitle,
                            subtitle = subtitle,
                            tabs = state.tabs,
                            activeTabId = state.activeTabId,
                            journalsActive = state.journalsActive,
                            onToggleSidebar = {
                                scope.launch {
                                    if (drawerState.isOpen) drawerState.close() else drawerState.open()
                                }
                            },
                            onOpenTabsSheet = { tabsSheetOpen = true },
                            onOpenProperties = { viewModel.togglePropertiesSheet(true) },
                            onOpenJournals = {
                                selectPrimaryDestination(PrimaryDestination.JOURNALS)
                            },
                            onNewNote = {
                                viewModel.closeMemoryGallery()
                                viewModel.closeMoodInsights()
                                viewModel.toggleListView(false)
                                viewModel.newScratchNote()
                            },
                            onOpenSettings = { viewModel.openSettings(SettingsCategory.APPEARANCE) },
                            onOpenExternalSaf = { openSafLauncher.launch(arrayOf("text/markdown", "text/plain", "*/*")) },
                            onSaveActive = { viewModel.saveActiveTab() },
                            onExportSaf = {
                                val suggested = state.activeTab?.title ?: "journal-${state.selectedDateIso}.md"
                                exportSafLauncher.launch(suggested)
                            },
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

                    val editorVisible = if (
                        activeDestination != PrimaryDestination.JOURNALS || state.showLockedNoteCard
                    ) {
                        false
                    } else if (state.journalsActive || activeTab == null) {
                        state.journalState?.exists == true
                    } else {
                        true
                    }

                    Box(modifier = Modifier.weight(1f)) {
                        AnimatedContent(
                            targetState = activeDestination,
                            transitionSpec = { fadeIn() togetherWith fadeOut() },
                            label = "destination-transition",
                        ) { destination ->
                            when (destination) {
                                PrimaryDestination.MEMORIES -> {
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
                                        onShareImage = { item -> shareGalleryImage(context, item) },
                                        onSaveImage = { item ->
                                            pendingGallerySaveItem = item
                                            saveGalleryImageLauncher.launch(java.io.File(item.imagePath).name)
                                        },
                                    )
                                }
                                PrimaryDestination.INSIGHTS -> {
                                    val ins = state.moodInsights
                                    if (ins != null) {
                                        MoodInsightsScreen(
                                            palette = palette,
                                            windowDays = state.insightsWindowDays,
                                            insights = ins,
                                            onSelectWindow = { viewModel.openMoodInsights(it) },
                                            onOpenNoteRel = { viewModel.openNoteFromInsightRel(it) },
                                        )
                                    }
                                }
                                PrimaryDestination.NOTES -> {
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
                                        pendingSwipeUndo = state.pendingSwipeUndo,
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
                                        onArchiveCard = { viewModel.archiveCardFromList(it) },
                                        onTrashCard = { viewModel.trashCardFromList(it) },
                                        onUndoSwipe = { viewModel.undoPendingSwipe() },
                                        onDismissSwipeUndo = { viewModel.dismissSwipeUndo() },
                                        onRestoreTrash = { viewModel.restoreTrashItem(it) },
                                        onDeleteTrashForever = { viewModel.deleteTrashForever(it) },
                                        onEmptyTrash = { viewModel.emptyTrash() },
                                    )
                                }
                                PrimaryDestination.JOURNALS -> {
                                    if (state.showLockedNoteCard) {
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
                                            onImageResize = { block, w, h -> viewModel.resizeImage(block, w, h) },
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
                                            onImageResize = { block, w, h -> viewModel.resizeImage(block, w, h) },
                                            onImageRemove = { block -> viewModel.removeImage(block) },
                                            resolveAssetPath = { src -> viewModel.resolveAssetPath(src, activeTab.path) },
                                            enhancements = viewModel.enhancementsFor(activeTab.value.text),
                                            onToggleChecklist = { viewModel.toggleChecklistAt(it) },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    AnimatedVisibility(
                        visible = editorVisible,
                        enter = slideInVertically { it / 2 } + fadeIn(),
                        exit = slideOutVertically { it / 2 } + fadeOut(),
                    ) {
                        RichFormatToolbar(
                            palette = palette,
                            activeStyle = state.activeStyle,
                            rawMode = state.rawMode,
                            defaultFontFamily = state.editorFontFamily,
                            defaultFontSize = state.editorFontSize,
                            onApplyPatch = { viewModel.applyStylePatch(it) },
                            onClearStyle = { viewModel.clearSelectionStyle() },
                            onInsertImage = { imagePickerLauncher.launch("image/*") },
                            onToggleRawMode = { viewModel.toggleRawMode() },
                        )
                    }

                    AnimatedVisibility(
                        visible = shouldShowBottomNav(
                            isTabletRail = isTabletRail,
                            imeVisible = imeVisible,
                            isLocked = state.appLocked,
                        ),
                        enter = slideInVertically { it } + fadeIn(),
                        exit = slideOutVertically { it } + fadeOut(),
                    ) {
                        FolioBottomNavBar(
                            palette = palette,
                            currentDestination = activeDestination,
                            onSelectDestination = selectPrimaryDestination,
                        )
                    }
                    }
                }
            }
        }

        if (tabsSheetOpen) {
            OpenTabsBottomSheet(
                palette = palette,
                tabs = state.tabs,
                activeTabId = state.activeTabId,
                journalsActive = state.journalsActive,
                onSelectJournals = { selectPrimaryDestination(PrimaryDestination.JOURNALS) },
                onSelectTab = {
                    viewModel.closeMemoryGallery()
                    viewModel.closeMoodInsights()
                    viewModel.toggleListView(false)
                    viewModel.selectTab(it)
                },
                onCloseTab = { viewModel.requestCloseTab(it) },
                onNewNote = {
                    viewModel.closeMemoryGallery()
                    viewModel.closeMoodInsights()
                    viewModel.toggleListView(false)
                    viewModel.newScratchNote()
                },
                onDismiss = { tabsSheetOpen = false },
            )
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

        if (state.settingsOpen) {
            SettingsModalSheet(
                palette = palette,
                activeCategory = state.settingsCategory,
                darkMode = state.darkMode,
                defaultFontFamily = state.editorFontFamily,
                defaultFontSize = state.editorFontSize,
                defaultTextColor = state.editorTextColor,
                defaultAccentColor = state.editorAccentColor,
                dailyReminder = state.dailyReminder,
                appLockStatus = state.appLockStatus,
                syncModal = state.syncModal,
                trashCount = state.trashItems.size,
                checkUpdatesOnStartup = state.checkUpdatesOnStartup,
                currentVersion = state.currentVersion,
                updateStatus = state.updateStatus,
                onSelectCategory = { viewModel.setSettingsCategory(it) },
                onToggleTheme = { viewModel.toggleTheme() },
                onSetDefaultFont = { viewModel.applyEditorDefaults(fontFamily = it) },
                onSetDefaultSize = { viewModel.applyEditorDefaults(fontSize = it) },
                onSetDefaultTextColor = {
                    viewModel.applyEditorDefaults(textColor = it, clearTextColor = it == null)
                },
                onSetDefaultAccentColor = {
                    viewModel.applyEditorDefaults(accentColor = it, clearAccentColor = it == null)
                },
                onToggleDailyReminder = {
                    if (!state.dailyReminder.enabled && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        val granted = ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
                        if (!granted) notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                    viewModel.toggleDailyJournalReminder()
                },
                onStepReminderHour = { viewModel.stepDailyReminderHour(it) },
                onSetReminderMinute = { viewModel.setDailyReminderMinute(it) },
                onSaveAppPin = { pin, idleMins, allowBio -> viewModel.saveAppLockPin(pin, idleMins, allowBio) },
                onUpdateAppLock = { enabled, idleMins, allowBio -> viewModel.updateAppLockSettings(enabled, idleMins, allowBio) },
                onLockAppNow = { viewModel.lockAppNow() },
                onClearAppPin = { viewModel.clearAppLockPin() },
                onUpdateSync = { viewModel.updateSyncModal(it) },
                onDiscoverRepos = { viewModel.discoverReposWithPat() },
                onSelectRepo = { viewModel.selectDiscoveredRepo(it) },
                onConnectPat = { viewModel.connectWithPat() },
                onSyncNow = { viewModel.triggerSyncNow() },
                onDisconnectSync = { viewModel.disconnectGitHub() },
                onExportWorkspaceZip = {
                    exportZipWorkspaceLauncher.launch("folio-backup-${java.time.LocalDate.now()}.zip")
                },
                onEmptyTrash = { viewModel.emptyTrash() },
                onCheckForUpdates = { viewModel.checkForUpdates(manual = true) },
                onSetCheckUpdatesOnStartup = { viewModel.setCheckUpdatesOnStartup(it) },
                onDismiss = { viewModel.closeSettings() },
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
                onUpdate = { width, height, align, xPercent, wrap ->
                    viewModel.updateImage(selectedImage, width, height, align, xPercent, wrap)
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
                canMoveToTrash = canMoveToTrash,
                relations = state.noteRelations,
                revisions = state.noteHistory,
                selectedRevisionId = state.selectedRevisionId,
                diffHunks = state.diffHunks,
                onPatchMetadata = { viewModel.patchActiveNoteMetadata(it) },
                onToggleFavoriteCategory = { viewModel.toggleActiveNoteFavoriteCategory(it) },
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
                onDismiss = { viewModel.togglePropertiesSheet(false) },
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

private fun shareGalleryImage(context: Context, item: FolioMemoryGalleryItem) {
    val srcFile = java.io.File(item.imagePath)
    if (!srcFile.isFile) {
        android.widget.Toast.makeText(context, "Image file not found.", android.widget.Toast.LENGTH_SHORT).show()
        return
    }
    val filesRoot = context.filesDir.canonicalPath
    val cacheRoot = context.cacheDir.canonicalPath
    val canonSrc = runCatching { srcFile.canonicalPath }.getOrDefault(srcFile.absolutePath)
    val shareFile = if (canonSrc.startsWith(filesRoot) || canonSrc.startsWith(cacheRoot)) {
        srcFile
    } else {
        val shareDir = java.io.File(context.cacheDir, "share").apply { mkdirs() }
        java.io.File(shareDir, srcFile.name).also { dst -> srcFile.copyTo(dst, overwrite = true) }
    }
    val uri = androidx.core.content.FileProvider.getUriForFile(
        context,
        "${context.packageName}.fileprovider",
        shareFile,
    )
    val shareIntent = Intent(Intent.ACTION_SEND).apply {
        type = galleryShareMimeType(item.imagePath)
        putExtra(Intent.EXTRA_STREAM, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(shareIntent, "Share Memory"))
}

