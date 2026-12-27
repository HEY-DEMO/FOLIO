package app.folio.notes.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.outlined.Star
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.ui.SidebarInlineMode
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioSidebarNote
import uniffi.folio_ffi.FolioSidebarSnapshot
import uniffi.folio_ffi.FolioSyncStatus
import java.io.File

@Composable
fun SidebarDrawerContent(
    palette: FolioPalette,
    sidebar: FolioSidebarSnapshot,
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
    onToggleFavorites: () -> Unit,
    onToggleFolders: () -> Unit,
    onOpenNote: (String) -> Unit,
    onToggleFavoriteInCat: (String?, String) -> Unit,
    onStartInline: (SidebarInlineMode) -> Unit,
    onInlineTextChange: (String) -> Unit,
    onCommitInline: () -> Unit,
    onCancelInline: () -> Unit,
) {
    Row(
        modifier = Modifier
            .width(276.dp)
            .fillMaxHeight()
            .background(palette.bgChrome),
    ) {
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            // Row 1: Collapse toggle + < > navigation arrows
            Row(
                modifier = Modifier.fillMaxWidth().height(28.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(onClick = onCollapse),
                    contentAlignment = Alignment.Center,
                ) {
                    SidebarToggleGlyph(color = palette.textSecondary)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    NavHistoryBtn(enabled = canGoBack, isBack = true, palette = palette, onClick = onBack)
                    NavHistoryBtn(enabled = canGoForward, isBack = false, palette = palette, onClick = onForward)
                }
            }

            // Row 2: SyncFolder pill + Account initial badge
            val workspaceLabel = File(syncFolderPath).name.ifEmpty { "FOLIO Sync" }
            val dotColor = when (syncStatus) {
                is FolioSyncStatus.Synced -> palette.accentPrimary
                is FolioSyncStatus.OfflinePending, is FolioSyncStatus.PendingLocal -> palette.textPrimary
                is FolioSyncStatus.Conflict, is FolioSyncStatus.Error -> palette.statusError
                else -> palette.textMuted
            }
            val accountInitial = githubUsername?.firstOrNull()?.uppercase() ?: "?"
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(6.dp))
                        .background(palette.bgTabActive)
                        .border(1.dp, palette.borderHairline, RoundedCornerShape(6.dp))
                        .clickable(onClick = onOpenSyncModal)
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(12.dp)
                            .clip(RoundedCornerShape(3.dp))
                            .background(dotColor),
                    )
                    Text(
                        text = workspaceLabel,
                        fontSize = 12.5.sp,
                        color = palette.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(CircleShape)
                        .background(palette.bgTabActive)
                        .border(1.dp, palette.borderHairline, CircleShape)
                        .clickable(onClick = onOpenSyncModal),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(text = accountInitial, color = palette.accentPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                }
            }

            // Row 3: Search bar + "+" New regular note
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .height(34.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(palette.bgCanvas)
                        .border(1.dp, palette.borderHairline, RoundedCornerShape(6.dp))
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Search,
                        contentDescription = null,
                        tint = palette.textSecondary,
                        modifier = Modifier.size(15.dp),
                    )
                    Box(modifier = Modifier.weight(1f)) {
                        if (searchQuery.isEmpty()) {
                            Text("Search notes", color = palette.textMuted, fontSize = 12.5.sp)
                        }
                        BasicTextField(
                            value = searchQuery,
                            onValueChange = onSearchChange,
                            singleLine = true,
                            textStyle = TextStyle(color = palette.textPrimary, fontSize = 12.5.sp),
                            cursorBrush = SolidColor(palette.accentPrimary),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    if (searchQuery.isNotEmpty()) {
                        Icon(
                            imageVector = Icons.Outlined.Close,
                            contentDescription = "Clear search",
                            tint = palette.textMuted,
                            modifier = Modifier.size(14.dp).clickable { onSearchChange("") },
                        )
                    }
                }
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(palette.bgTabActive)
                        .border(1.dp, palette.borderHairline, RoundedCornerShape(6.dp))
                        .clickable { onStartInline(SidebarInlineMode.NewNoteInFolder(null)) },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.Add, contentDescription = "New regular note", tint = palette.textPrimary, modifier = Modifier.size(16.dp))
                }
            }

            // Primary navigation
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                SidebarNavRow(
                    label = "Journals",
                    icon = Icons.Outlined.CalendarMonth,
                    active = journalsActive,
                    palette = palette,
                    onClick = onOpenJournals,
                )
                SidebarNavRow(
                    label = "Settings & GitHub Sync",
                    icon = Icons.Outlined.Settings,
                    active = false,
                    palette = palette,
                    onClick = onOpenSyncModal,
                )
            }

            HorizontalDivider(color = palette.borderHairline)

            // Scrollable Favorites & Folders sections
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                // Favorites header
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = (if (favoritesExpanded) "▾ " else "▸ ") + "Favorites",
                        color = palette.textSecondary,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.clickable(onClick = onToggleFavorites).padding(vertical = 2.dp),
                    )
                    SmallActionChip(label = "+ Cat", palette = palette) {
                        onStartInline(SidebarInlineMode.NewCategory)
                    }
                }

                if (inlineMode is SidebarInlineMode.NewCategory) {
                    InlineInputBox(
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
                            color = palette.textMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp),
                        )
                    } else {
                        populated.forEach { cat ->
                            Text(
                                text = "${cat.name} (${cat.notes.size})",
                                color = palette.textMuted,
                                fontSize = 11.sp,
                                modifier = Modifier.padding(start = 6.dp, top = 2.dp),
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

                Spacer(modifier = Modifier.height(4.dp))

                // Folders header
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = (if (foldersExpanded) "▾ " else "▸ ") + "Folders",
                        color = palette.textSecondary,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.clickable(onClick = onToggleFolders).padding(vertical = 2.dp),
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        SmallActionChip(label = "+ Folder", palette = palette) {
                            onStartInline(SidebarInlineMode.NewFolder)
                        }
                        SmallActionChip(label = "+ Note", palette = palette) {
                            onStartInline(SidebarInlineMode.NewNoteInFolder(null))
                        }
                    }
                }

                if (inlineMode is SidebarInlineMode.NewFolder) {
                    InlineInputBox(
                        placeholder = "Folder name (e.g. work)…",
                        text = inlineText,
                        palette = palette,
                        onTextChange = onInlineTextChange,
                        onCommit = onCommitInline,
                        onCancel = onCancelInline,
                    )
                } else if (inlineMode is SidebarInlineMode.NewNoteInFolder) {
                    val ph = inlineMode.folderRel?.let { "New note in $it…" } ?: "New regular note name…"
                    InlineInputBox(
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
                                .padding(top = 4.dp, start = 4.dp, end = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(Icons.Outlined.Folder, contentDescription = null, tint = palette.textSecondary, modifier = Modifier.size(14.dp))
                                Text(
                                    text = folder,
                                    color = palette.textSecondary,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            if (folder != "journals") {
                                SmallActionChip(label = "+", palette = palette) {
                                    onStartInline(SidebarInlineMode.NewNoteInFolder(folder))
                                }
                            }
                        }

                        grouped[folder].orEmpty().forEach { entry ->
                            SidebarNoteRow(
                                title = entry.title,
                                isActive = !journalsActive && activeNotePath == entry.path,
                                isFavorited = entry.favoritedCategories.isNotEmpty(),
                                palette = palette,
                                indentDp = 12,
                                onClick = { onOpenNote(entry.path) },
                                onToggleStar = { onToggleFavoriteInCat(null, entry.path) },
                            )
                        }
                    }

                    if (rootNotes.isEmpty() && folderNames.isEmpty()) {
                        Text(
                            text = if (searchQuery.isBlank()) "No notes yet. Tap + Note to create one." else "No matching notes.",
                            color = palette.textMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(6.dp),
                        )
                    }
                }
            }
        }
        Box(modifier = Modifier.width(1.dp).fillMaxHeight().background(palette.borderHairline))
    }
}

@Composable
private fun NavHistoryBtn(
    enabled: Boolean,
    isBack: Boolean,
    palette: FolioPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(26.dp)
            .clip(RoundedCornerShape(5.dp))
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = if (isBack) Icons.AutoMirrored.Outlined.KeyboardArrowLeft else Icons.AutoMirrored.Outlined.KeyboardArrowRight,
            contentDescription = if (isBack) "Back" else "Forward",
            tint = if (enabled) palette.textPrimary else palette.textMuted,
            modifier = Modifier.size(18.dp),
        )
    }
}

@Composable
private fun SidebarNavRow(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    active: Boolean,
    palette: FolioPalette,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(6.dp))
            .background(if (active) palette.bgTabActive else palette.bgChrome)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(icon, contentDescription = null, tint = if (active) palette.accentPrimary else palette.textSecondary, modifier = Modifier.size(16.dp))
        Text(label, color = if (active) palette.textPrimary else palette.textSecondary, fontSize = 13.sp, fontWeight = if (active) FontWeight.Medium else FontWeight.Normal)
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
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = indentDp.dp)
            .clip(RoundedCornerShape(5.dp))
            .background(if (isActive) palette.bgTabActive else palette.bgChrome)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(Icons.Outlined.Description, contentDescription = null, tint = palette.textMuted, modifier = Modifier.size(14.dp))
        Text(
            text = title,
            color = if (isActive) palette.textPrimary else palette.textSecondary,
            fontSize = 12.5.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Icon(
            imageVector = Icons.Outlined.Star,
            contentDescription = "Favorite",
            tint = if (isFavorited) palette.accentPrimary else palette.textMuted,
            modifier = Modifier.size(14.dp).clickable(onClick = onToggleStar),
        )
    }
}

@Composable
private fun SmallActionChip(
    label: String,
    palette: FolioPalette,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(4.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp, vertical = 2.dp),
    ) {
        Text(text = label, color = palette.textSecondary, fontSize = 11.sp)
    }
}

@Composable
private fun InlineInputBox(
    placeholder: String,
    text: String,
    palette: FolioPalette,
    onTextChange: (String) -> Unit,
    onCommit: () -> Unit,
    onCancel: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(6.dp))
            .background(palette.bgCanvas)
            .border(1.dp, palette.accentPrimary, RoundedCornerShape(6.dp))
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(modifier = Modifier.weight(1f)) {
            if (text.isEmpty()) {
                Text(placeholder, color = palette.textMuted, fontSize = 12.sp)
            }
            BasicTextField(
                value = text,
                onValueChange = onTextChange,
                singleLine = true,
                textStyle = TextStyle(color = palette.textPrimary, fontSize = 12.sp),
                cursorBrush = SolidColor(palette.accentPrimary),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { onCommit() }),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Text("Add", color = palette.accentPrimary, fontSize = 11.5.sp, fontWeight = FontWeight.Medium, modifier = Modifier.clickable(onClick = onCommit))
        Icon(Icons.Outlined.Close, contentDescription = "Cancel", tint = palette.textMuted, modifier = Modifier.size(14.dp).clickable(onClick = onCancel))
    }
}
