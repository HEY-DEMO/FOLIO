package app.folio.notes

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import app.folio.notes.ui.FolioViewModel
import app.folio.notes.ui.PendingModalUi
import app.folio.notes.ui.components.JournalPane
import app.folio.notes.ui.components.MarkdownEditorPane
import app.folio.notes.ui.components.PendingConfirmDialog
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
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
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
                FolioAppScreen(viewModel = vm)
            }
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

    BackHandler(enabled = drawerState.isOpen || state.canGoBack || !state.journalsActive) {
        when {
            drawerState.isOpen -> scope.launch { drawerState.close() }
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
                        viewModel.openJournalsView()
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
                        onOpenJournals = { viewModel.openJournalsView() },
                        onSelectTab = { viewModel.selectTab(it) },
                        onCloseTab = { viewModel.requestCloseTab(it) },
                        onNewNote = { viewModel.newScratchNote() },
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

                    Box(modifier = Modifier.weight(1f)) {
                        if (state.journalsActive || activeTab == null) {
                            JournalPane(
                                palette = palette,
                                selectedDateIso = state.selectedDateIso,
                                weekDays = state.weekDays,
                                journalState = state.journalState,
                                journalValue = state.journalValue,
                                journalSpans = state.journalSpans,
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
                            )
                        } else {
                            MarkdownEditorPane(
                                palette = palette,
                                value = activeTab.value,
                                spans = activeTab.spans,
                                placeholder = "Write Markdown…",
                                onValueChange = { viewModel.onActiveTabTextChanged(it) },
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
    }
}

private data class Tuple4(
    val path: String,
    val dirty: Boolean,
    val eol: String,
    val stats: FolioTextStats,
)
