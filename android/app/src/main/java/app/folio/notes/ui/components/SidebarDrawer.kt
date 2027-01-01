package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.MenuOpen
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Archive
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Insights
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.MenuOpen
import androidx.compose.material.icons.rounded.Notes
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.StarBorder
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.NavigationDrawerItemDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.folio.notes.R
import app.folio.notes.ui.SidebarInlineMode
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioNoteListScope
import uniffi.folio_ffi.FolioSidebarNote
import uniffi.folio_ffi.FolioSidebarSnapshot
import uniffi.folio_ffi.FolioSyncStatus
import uniffi.folio_ffi.FolioWorkspaceFacets
import java.io.File

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SidebarDrawerContent(
    palette: FolioPalette,
    sidebar: FolioSidebarSnapshot,
    facets: FolioWorkspaceFacets,
    trashCount: Int,
    trashActive: Boolean,
    appLockEnabled: Boolean,
    syncFolderPath: String,
    githubUsername: String?,
    syncStatus: FolioSyncStatus,
    journalsActive: Boolean,
    activeNotePath: String?,
    searchQuery: String,
    favoritesExpanded: Boolean,
    foldersExpanded: Boolean,
    canGoBack: Boolean,
    canGoForward: Boolean,
    inlineMode: SidebarInlineMode?,
    inlineText: String,
    onCollapse: () -> Unit,
    onBack: () -> Unit,
    onForward: () -> Unit,
    onSearchChange: (String) -> Unit,
    onOpenSyncModal: () -> Unit,
    onOpenJournals: () -> Unit,
    onSelectListScope: (FolioNoteListScope) -> Unit,
    onOpenTrash: () -> Unit,
    onOpenInsights: () -> Unit,
    onOpenMemories: () -> Unit,
    onExportWorkspaceZip: () -> Unit,
    onOpenAppLock: () -> Unit,
    onToggleFavorites: () -> Unit,
    onToggleFolders: () -> Unit,
    onOpenNote: (String) -> Unit,
    onToggleFavoriteInCat: (String?, String) -> Unit,
    onStartInline: (SidebarInlineMode) -> Unit,
    onInlineTextChange: (String) -> Unit,
    onCommitInline: () -> Unit,
    onCancelInline: () -> Unit,
) {
    ModalDrawerSheet(
        modifier = Modifier.width(308.dp),
        drawerContainerColor = palette.bgChrome,
        drawerContentColor = palette.textPrimary,
        drawerShape = RoundedCornerShape(topEnd = 24.dp, bottomEnd = 24.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxHeight()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // Drawer top header: logo + FOLIO + navigation controls
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Image(
                        painter = painterResource(id = R.drawable.folio_logo),
                        contentDescription = "FOLIO",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier
                            .size(28.dp)
                            .clip(RoundedCornerShape(7.dp)),
                    )
                    Text(
                        text = "FOLIO",
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.textPrimary,
                    )
                }

                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = onBack, enabled = canGoBack, modifier = Modifier.size(36.dp)) {
                        Icon(
                            imageVector = Icons.Rounded.ChevronLeft,
                            contentDescription = "Back",
                            tint = if (canGoBack) palette.textPrimary else palette.textMuted,
                        )
                    }
                    IconButton(onClick = onForward, enabled = canGoForward, modifier = Modifier.size(36.dp)) {
                        Icon(
                            imageVector = Icons.Rounded.ChevronRight,
                            contentDescription = "Forward",
                            tint = if (canGoForward) palette.textPrimary else palette.textMuted,
                        )
                    }
                    IconButton(onClick = onCollapse, modifier = Modifier.size(36.dp)) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.MenuOpen,
                            contentDescription = "Collapse sidebar",
                            tint = palette.textSecondary,
                        )
                    }
                }
            }

            // Account / GitHub Sync Card
            val workspaceLabel = File(syncFolderPath).name.ifEmpty { "sync_repo" }
            val dotColor = when (syncStatus) {
                is FolioSyncStatus.Synced -> palette.accentPrimary
                is FolioSyncStatus.OfflinePending, is FolioSyncStatus.PendingLocal -> palette.textPrimary
                is FolioSyncStatus.Conflict, is FolioSyncStatus.Error -> palette.statusError
                else -> palette.textMuted
            }
            val accountInitial = githubUsername?.firstOrNull()?.uppercase() ?: "?"
            Surface(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .clickable(onClick = onOpenSyncModal),
                shape = RoundedCornerShape(14.dp),
                color = palette.bgTabActive,
                border = BorderStroke(1.dp, palette.borderHairline),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(dotColor),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = githubUsername?.let { "@$it" } ?: "Not Connected",
                            style = MaterialTheme.typography.titleSmall,
                            color = palette.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "Folder: $workspaceLabel",
                            style = MaterialTheme.typography.labelSmall,
                            color = palette.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .background(palette.accentPrimary.copy(alpha = 0.16f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = accountInitial,
                            style = MaterialTheme.typography.labelLarge,
                            color = palette.accentPrimary,
                        )
                    }
                }
            }

            // Search bar + New regular note button
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedTextField(
                    value = searchQuery,
                    onValueChange = onSearchChange,
                    placeholder = {
                        Text("Search notes", style = MaterialTheme.typography.bodyMedium, color = palette.textMuted)
                    },
                    leadingIcon = {
                        Icon(Icons.Rounded.Search, contentDescription = null, tint = palette.textSecondary)
                    },
                    trailingIcon = {
                        if (searchQuery.isNotEmpty()) {
                            IconButton(onClick = { onSearchChange("") }, modifier = Modifier.size(28.dp)) {
                                Icon(Icons.Rounded.Close, contentDescription = "Clear", tint = palette.textSecondary, modifier = Modifier.size(16.dp))
                            }
                        }
                    },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp),
                    textStyle = MaterialTheme.typography.bodyMedium.copy(color = palette.textPrimary),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = palette.bgCanvas,
                        unfocusedContainerColor = palette.bgCanvas,
                        focusedBorderColor = palette.accentPrimary,
                        unfocusedBorderColor = palette.borderHairline,
                    ),
                    modifier = Modifier.weight(1f),
                )

                FilledTonalIconButton(
                    onClick = { onStartInline(SidebarInlineMode.NewNoteInFolder(null)) },
                    modifier = Modifier.size(48.dp),
                    shape = RoundedCornerShape(14.dp),
                    colors = IconButtonDefaults.filledTonalIconButtonColors(
                        containerColor = palette.bgTabActive,
                        contentColor = palette.accentPrimary,
                    ),
                ) {
                    Icon(Icons.Rounded.Add, contentDescription = "New regular note")
                }
            }

            // Material 3 Navigation Items
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                val navColors = NavigationDrawerItemDefaults.colors(
                    selectedContainerColor = palette.accentPrimary.copy(alpha = 0.14f),
                    unselectedContainerColor = Color.Transparent,
                    selectedIconColor = palette.accentPrimary,
                    unselectedIconColor = palette.textSecondary,
                    selectedTextColor = palette.accentPrimary,
                    unselectedTextColor = palette.textPrimary,
                )
                NavigationDrawerItem(
                    label = { Text("All Notes", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.Notes, contentDescription = null) },
                    selected = false,
                    onClick = { onSelectListScope(FolioNoteListScope.AllNotes) },
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = { Text("Journals", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.CalendarMonth, contentDescription = null) },
                    selected = journalsActive,
                    onClick = onOpenJournals,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = { Text("Archive", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.Archive, contentDescription = null) },
                    selected = false,
                    onClick = { onSelectListScope(FolioNoteListScope.Archive) },
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = {
                        Text(
                            if (trashCount > 0) "Trash ($trashCount)" else "Trash",
                            style = MaterialTheme.typography.titleSmall,
                        )
                    },
                    icon = { Icon(Icons.Rounded.DeleteOutline, contentDescription = null) },
                    selected = trashActive,
                    onClick = onOpenTrash,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = { Text("Mood Insights", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.Insights, contentDescription = null) },
                    selected = false,
                    onClick = onOpenInsights,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = { Text("Memory Gallery", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.PhotoLibrary, contentDescription = null) },
                    selected = false,
                    onClick = onOpenMemories,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = { Text("Backup Workspace (.zip)", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.Download, contentDescription = null) },
                    selected = false,
                    onClick = onExportWorkspaceZip,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = { Text("GitHub Sync & Settings", style = MaterialTheme.typography.titleSmall) },
                    icon = { Icon(Icons.Rounded.Settings, contentDescription = null) },
                    selected = false,
                    onClick = onOpenSyncModal,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
                NavigationDrawerItem(
                    label = {
                        Text(
                            if (appLockEnabled) "App Lock (ON)" else "App Lock Security",
                            style = MaterialTheme.typography.titleSmall,
                        )
                    },
                    icon = { Icon(Icons.Rounded.Lock, contentDescription = null) },
                    selected = appLockEnabled,
                    onClick = onOpenAppLock,
                    colors = navColors,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.height(46.dp),
                )
            }

            if (facets.colors.isNotEmpty() || facets.tags.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (facets.colors.isNotEmpty()) {
                        Text("Colors", style = MaterialTheme.typography.labelSmall, color = palette.textMuted)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            facets.colors.forEach { cc ->
                                Row(
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(palette.bgCanvas)
                                        .clickable { onSelectListScope(FolioNoteListScope.Color(cc.color)) }
                                        .padding(horizontal = 8.dp, vertical = 4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                                ) {
                                    Box(modifier = Modifier.size(10.dp).clip(CircleShape).background(noteColorToCompose(cc.color)))
                                    Text("${cc.count}", style = MaterialTheme.typography.labelSmall, color = palette.textSecondary)
                                }
                            }
                        }
                    }
                    if (facets.tags.isNotEmpty()) {
                        Text("Tags", style = MaterialTheme.typography.labelSmall, color = palette.textMuted)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            facets.tags.forEach { tc ->
                                Text(
                                    text = "#${tc.tag} (${tc.count})",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = palette.accentPrimary,
                                    modifier = Modifier
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(palette.bgCanvas)
                                        .clickable { onSelectListScope(FolioNoteListScope.Tag(tc.tag)) }
                                        .padding(horizontal = 8.dp, vertical = 4.dp),
                                )
                            }
                        }
                    }
                }
            }

            HorizontalDivider(color = palette.borderHairline)

            // Scrollable Favorites & Folders
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                SectionHeaderRow(
                    title = "Favorites",
                    expanded = favoritesExpanded,
                    palette = palette,
                    onToggle = onToggleFavorites,
                    actions = {
                        TextButton(
                            onClick = { onStartInline(SidebarInlineMode.NewCategory) },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                        ) {
                            Text("+ Category", style = MaterialTheme.typography.labelMedium, color = palette.accentPrimary)
                        }
                    },
                )

                if (inlineMode is SidebarInlineMode.NewCategory) {
                    InlineInputCard(
                        placeholder = "Category name…",
                        text = inlineText,
                        palette = palette,
                        onTextChange = onInlineTextChange,
                        onCommit = onCommitInline,
                        onCancel = onCancelInline,
                    )
                }

                if (favoritesExpanded) {
                    val populated = sidebar.favoriteCategories.filter { it.notes.isNotEmpty() || it.name != "Default" }
                    if (populated.isEmpty()) {
                        Text(
                            text = "No favorites yet",
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.textMuted,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
                        )
                    } else {
                        populated.forEach { cat ->
                            Text(
                                text = "${cat.name} (${cat.notes.size})",
                                style = MaterialTheme.typography.labelSmall,
                                color = palette.textMuted,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 2.dp),
                            )
                            cat.notes.forEach { path ->
                                val title = File(path).name.ifEmpty { path }
                                SidebarNoteRow(
                                    title = title,
                                    isActive = !journalsActive && activeNotePath == path,
                                    isFavorited = true,
                                    palette = palette,
                                    onClick = { onOpenNote(path) },
                                    onToggleStar = { onToggleFavoriteInCat(cat.name, path) },
                                )
                            }
                        }
                    }
                }

                SectionHeaderRow(
                    title = "Folders & Notes",
                    expanded = foldersExpanded,
                    palette = palette,
                    onToggle = onToggleFolders,
                    actions = {
                        Row {
                            TextButton(
                                onClick = { onStartInline(SidebarInlineMode.NewFolder) },
                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp),
                            ) {
                                Text("+ Folder", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                            }
                            TextButton(
                                onClick = { onStartInline(SidebarInlineMode.NewNoteInFolder(null)) },
                                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp),
                            ) {
                                Text("+ Note", style = MaterialTheme.typography.labelMedium, color = palette.accentPrimary)
                            }
                        }
                    },
                )

                if (inlineMode is SidebarInlineMode.NewFolder) {
                    InlineInputCard(
                        placeholder = "Folder name (e.g. work)…",
                        text = inlineText,
                        palette = palette,
                        onTextChange = onInlineTextChange,
                        onCommit = onCommitInline,
                        onCancel = onCancelInline,
                    )
                } else if (inlineMode is SidebarInlineMode.NewNoteInFolder) {
                    val ph = inlineMode.folderRel?.let { "New note in $it…" } ?: "New regular note name…"
                    InlineInputCard(
                        placeholder = ph,
                        text = inlineText,
                        palette = palette,
                        onTextChange = onInlineTextChange,
                        onCommit = onCommitInline,
                        onCancel = onCancelInline,
                    )
                }

                if (foldersExpanded) {
                    val grouped: Map<String?, List<FolioSidebarNote>> = sidebar.notes.groupBy { it.folder }
                    val rootNotes = grouped[null].orEmpty()
                    val folderNames = (sidebar.folders + grouped.keys.filterNotNull()).distinct().sorted()

                    rootNotes.forEach { entry ->
                        SidebarNoteRow(
                            title = entry.title,
                            isActive = !journalsActive && activeNotePath == entry.path,
                            isFavorited = entry.favoritedCategories.isNotEmpty(),
                            palette = palette,
                            onClick = { onOpenNote(entry.path) },
                            onToggleStar = { onToggleFavoriteInCat(null, entry.path) },
                        )
                    }

                    folderNames.forEach { folder ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(top = 6.dp, start = 8.dp, end = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Folder,
                                    contentDescription = null,
                                    tint = palette.textSecondary,
                                    modifier = Modifier.size(16.dp),
                                )
                                Text(
                                    text = folder,
                                    style = MaterialTheme.typography.labelLarge,
                                    color = palette.textSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (folder != "journals") {
                                IconButton(
                                    onClick = { onStartInline(SidebarInlineMode.NewNoteInFolder(folder)) },
                                    modifier = Modifier.size(30.dp),
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.Add,
                                        contentDescription = "New note in $folder",
                                        tint = palette.textSecondary,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }

                        grouped[folder].orEmpty().forEach { entry ->
                            SidebarNoteRow(
                                title = entry.title,
                                isActive = !journalsActive && activeNotePath == entry.path,
                                isFavorited = entry.favoritedCategories.isNotEmpty(),
                                palette = palette,
                                indentDp = 16,
                                onClick = { onOpenNote(entry.path) },
                                onToggleStar = { onToggleFavoriteInCat(null, entry.path) },
                            )
                        }
                    }

                    if (rootNotes.isEmpty() && folderNames.isEmpty()) {
                        Text(
                            text = if (searchQuery.isBlank()) "No notes yet. Tap + Note to create one." else "No matching notes.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.textMuted,
                            modifier = Modifier.padding(12.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SectionHeaderRow(
    title: String,
    expanded: Boolean,
    palette: FolioPalette,
    onToggle: () -> Unit,
    actions: @Composable () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClick = onToggle)
                .padding(horizontal = 4.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Icon(
                imageVector = if (expanded) Icons.Rounded.ExpandLess else Icons.Rounded.ExpandMore,
                contentDescription = null,
                tint = palette.textSecondary,
                modifier = Modifier.size(18.dp),
            )
            Text(
                text = title,
                style = MaterialTheme.typography.labelLarge,
                color = palette.textSecondary,
            )
        }
        actions()
    }
}

@Composable
private fun SidebarNoteRow(
    title: String,
    isActive: Boolean,
    isFavorited: Boolean,
    palette: FolioPalette,
    indentDp: Int = 0,
    onClick: () -> Unit,
    onToggleStar: () -> Unit,
) {
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = indentDp.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick),
        shape = RoundedCornerShape(10.dp),
        color = if (isActive) palette.bgTabActive else Color.Transparent,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(
                imageVector = Icons.Rounded.Description,
                contentDescription = null,
                tint = if (isActive) palette.accentPrimary else palette.textMuted,
                modifier = Modifier.size(16.dp),
            )
            Text(
                text = title,
                style = MaterialTheme.typography.bodyMedium,
                color = if (isActive) palette.textPrimary else palette.textSecondary,
                fontWeight = if (isActive) FontWeight.Medium else FontWeight.Normal,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Icon(
                imageVector = if (isFavorited) Icons.Rounded.Star else Icons.Rounded.StarBorder,
                contentDescription = "Favorite",
                tint = if (isFavorited) palette.accentPrimary else palette.textMuted,
                modifier = Modifier
                    .size(18.dp)
                    .clickable(onClick = onToggleStar),
            )
        }
    }
}

@Composable
private fun InlineInputCard(
    placeholder: String,
    text: String,
    palette: FolioPalette,
    onTextChange: (String) -> Unit,
    onCommit: () -> Unit,
    onCancel: () -> Unit,
) {
    OutlinedTextField(
        value = text,
        onValueChange = onTextChange,
        placeholder = {
            Text(placeholder, style = MaterialTheme.typography.bodyMedium, color = palette.textMuted)
        },
        singleLine = true,
        shape = RoundedCornerShape(12.dp),
        textStyle = MaterialTheme.typography.bodyMedium.copy(color = palette.textPrimary),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onCommit() }),
        trailingIcon = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(
                    onClick = onCommit,
                    contentPadding = PaddingValues(horizontal = 8.dp),
                ) {
                    Text("Add", style = MaterialTheme.typography.labelMedium, color = palette.accentPrimary)
                }
                IconButton(onClick = onCancel, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.Rounded.Close, contentDescription = "Cancel", tint = palette.textMuted, modifier = Modifier.size(16.dp))
                }
            }
        },
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = palette.bgCanvas,
            unfocusedContainerColor = palette.bgCanvas,
            focusedBorderColor = palette.accentPrimary,
            unfocusedBorderColor = palette.borderHairline,
        ),
        modifier = Modifier.fillMaxWidth(),
    )
}
