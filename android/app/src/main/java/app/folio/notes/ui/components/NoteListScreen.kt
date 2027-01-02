package app.folio.notes.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Sort
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Archive
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.ExpandLess
import androidx.compose.material.icons.rounded.ExpandMore
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes
import uniffi.folio_ffi.FolioHeatmapDay
import uniffi.folio_ffi.FolioMonthHeatmap
import uniffi.folio_ffi.FolioNoteCard
import uniffi.folio_ffi.FolioNoteColor
import uniffi.folio_ffi.FolioNoteListScope
import uniffi.folio_ffi.FolioNoteSortOrder
import uniffi.folio_ffi.FolioTrashItem
import uniffi.folio_ffi.FolioTrashKind
import java.time.Instant
import java.time.Month
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle as JavaTextStyle
import java.util.Locale

fun noteColorToCompose(color: FolioNoteColor): Color = when (color) {
    FolioNoteColor.RED -> Color(0xFFEF4444)
    FolioNoteColor.ORANGE -> Color(0xFFF97316)
    FolioNoteColor.YELLOW -> Color(0xFFEAB308)
    FolioNoteColor.GREEN -> Color(0xFF22C55E)
    FolioNoteColor.BLUE -> Color(0xFF3B82F6)
    FolioNoteColor.PURPLE -> Color(0xFFA855F7)
    FolioNoteColor.PINK -> Color(0xFFEC4899)
    FolioNoteColor.GRAY -> Color(0xFF94A3B8)
}

private fun noteColorName(color: FolioNoteColor): String = when (color) {
    FolioNoteColor.RED -> "Red"
    FolioNoteColor.ORANGE -> "Orange"
    FolioNoteColor.YELLOW -> "Yellow"
    FolioNoteColor.GREEN -> "Green"
    FolioNoteColor.BLUE -> "Blue"
    FolioNoteColor.PURPLE -> "Purple"
    FolioNoteColor.PINK -> "Pink"
    FolioNoteColor.GRAY -> "Gray"
}

private fun moodEmojiFor(mood: UByte?): String? = when (mood?.toInt()) {
    1 -> "😞"
    2 -> "😕"
    3 -> "😐"
    4 -> "🙂"
    5 -> "🤩"
    else -> null
}

private fun sortLabel(sort: FolioNoteSortOrder): String = when (sort) {
    FolioNoteSortOrder.UPDATED_DESC -> "Recent"
    FolioNoteSortOrder.CREATED_DESC -> "Created"
    FolioNoteSortOrder.TITLE_ASC -> "A–Z"
}

sealed interface PendingSwipeUndo {
    data class Trashed(val trashId: String, val title: String) : PendingSwipeUndo
    data class Archived(val path: String, val previousArchived: Boolean, val title: String) : PendingSwipeUndo
}

fun formatSwipeUndoLabel(undo: PendingSwipeUndo): String = when (undo) {
    is PendingSwipeUndo.Trashed -> "Moved \"${undo.title}\" to Trash"
    is PendingSwipeUndo.Archived -> if (undo.previousArchived) {
        "Unarchived \"${undo.title}\""
    } else {
        "Archived \"${undo.title}\""
    }
}

fun resolveHeatmapToggleLabel(collapsed: Boolean): String =
    if (collapsed) "Show Calendar Heatmap" else "Hide Calendar Heatmap"

private fun heatmapCellColor(day: FolioHeatmapDay, palette: FolioPalette): Color =
    day.mood?.let { palette.moodTint(it) } ?: when (day.activityLevel.toInt()) {
        0 -> palette.bgCanvas
        1 -> palette.accentPrimary.copy(alpha = 0.20f)
        2 -> palette.accentPrimary.copy(alpha = 0.36f)
        3 -> palette.accentPrimary.copy(alpha = 0.56f)
        else -> palette.accentPrimary
    }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NoteListScreen(
    palette: FolioPalette,
    scope: FolioNoteListScope,
    trashMode: Boolean,
    trashItems: List<FolioTrashItem>,
    sort: FolioNoteSortOrder,
    searchQuery: String,
    cards: List<FolioNoteCard>,
    heatmap: FolioMonthHeatmap?,
    selectedDateIso: String,
    pendingSwipeUndo: PendingSwipeUndo? = null,
    onBackToEditor: () -> Unit,
    onNewNote: () -> Unit,
    onSelectScope: (FolioNoteListScope) -> Unit,
    onCycleSort: () -> Unit,
    onSearchChange: (String) -> Unit,
    onPrevMonth: () -> Unit,
    onNextMonth: () -> Unit,
    onSelectHeatmapDate: (String) -> Unit,
    onOpenCard: (FolioNoteCard) -> Unit,
    onArchiveCard: (FolioNoteCard) -> Unit = {},
    onTrashCard: (FolioNoteCard) -> Unit = {},
    onUndoSwipe: () -> Unit = {},
    onDismissSwipeUndo: () -> Unit = {},
    onRestoreTrash: (String) -> Unit,
    onDeleteTrashForever: (String) -> Unit,
    onEmptyTrash: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (trashMode) {
        TrashListView(
            palette = palette,
            trashItems = trashItems,
            onBackToEditor = onBackToEditor,
            onRestoreTrash = onRestoreTrash,
            onDeleteTrashForever = onDeleteTrashForever,
            onEmptyTrash = onEmptyTrash,
            modifier = modifier,
        )
        return
    }
    var heatmapCollapsed by remember { mutableStateOf(false) }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(palette.bgCanvas),
    ) {
    Column(
        modifier = Modifier.fillMaxSize(),
    ) {
        // Header row + Sort
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.bgChrome)
                .padding(horizontal = 14.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = when (scope) {
                    is FolioNoteListScope.AllNotes -> "All Notes"
                    is FolioNoteListScope.Journals -> "Journals"
                    is FolioNoteListScope.Favorites -> "Favorites"
                    is FolioNoteListScope.Archive -> "Archive"
                    is FolioNoteListScope.Tag -> "#${scope.tag}"
                    is FolioNoteListScope.Color -> "Color: ${noteColorName(scope.color)}"
                    is FolioNoteListScope.Folder -> scope.relativePath
                },
                color = palette.textPrimary,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            Surface(
                onClick = onCycleSort,
                shape = CircleShape,
                color = palette.bgCard,
                border = BorderStroke(1.dp, palette.borderSubtle),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(Icons.AutoMirrored.Rounded.Sort, contentDescription = null, tint = palette.textSecondary, modifier = Modifier.size(16.dp))
                    Text(sortLabel(sort), color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                }
            }
        }

        // Scope filter chips
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            listOf(
                "All" to FolioNoteListScope.AllNotes,
                "Journals" to FolioNoteListScope.Journals,
                "Favs" to FolioNoteListScope.Favorites,
                "Archive" to FolioNoteListScope.Archive,
            ).forEach { (label, target) ->
                val selected = scope == target
                FilterChip(
                    selected = selected,
                    onClick = { onSelectScope(target) },
                    label = { Text(label) },
                    colors = FilterChipDefaults.filterChipColors(
                        selectedContainerColor = palette.bgTabActive,
                        selectedLabelColor = palette.accentPrimary,
                        containerColor = palette.bgChrome,
                        labelColor = palette.textSecondary,
                    ),
                )
            }
        }

        // Search pill
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 6.dp)
                .clip(CircleShape)
                .background(palette.bgCard)
                .border(1.dp, palette.borderSubtle, CircleShape)
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.Rounded.Search, contentDescription = null, tint = palette.textMuted, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(10.dp))
            Box(modifier = Modifier.weight(1f)) {
                if (searchQuery.isEmpty()) {
                    Text("Search notes & journals…", color = palette.textMuted, style = MaterialTheme.typography.bodyMedium)
                }
                BasicTextField(
                    value = searchQuery,
                    onValueChange = onSearchChange,
                    singleLine = true,
                    textStyle = TextStyle(color = palette.textPrimary, fontSize = 14.sp),
                    cursorBrush = SolidColor(palette.accentPrimary),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            if (searchQuery.isNotEmpty()) {
                Icon(
                    Icons.Rounded.Close,
                    contentDescription = "Clear search",
                    tint = palette.textSecondary,
                    modifier = Modifier
                        .size(18.dp)
                        .clickable { onSearchChange("") },
                )
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 8.dp, bottom = 92.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (scope is FolioNoteListScope.Journals && heatmap != null) {
                item(key = "heatmap") {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(FolioShapes.SmallShape)
                                .clickable { heatmapCollapsed = !heatmapCollapsed }
                                .padding(horizontal = 4.dp, vertical = 2.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = resolveHeatmapToggleLabel(heatmapCollapsed),
                                style = MaterialTheme.typography.labelMedium,
                                color = palette.textSecondary,
                            )
                            Icon(
                                imageVector = if (heatmapCollapsed) Icons.Rounded.ExpandMore else Icons.Rounded.ExpandLess,
                                contentDescription = null,
                                tint = palette.textSecondary,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        AnimatedVisibility(visible = !heatmapCollapsed) {
                            ActivityHeatmapCard(
                                palette = palette,
                                heatmap = heatmap,
                                selectedDateIso = selectedDateIso,
                                onPrevMonth = onPrevMonth,
                                onNextMonth = onNextMonth,
                                onSelectDate = onSelectHeatmapDate,
                            )
                        }
                    }
                }
            }

            if (cards.isEmpty()) {
                item(key = "empty") {
                    Text(
                        text = "No matching notes yet.",
                        color = palette.textMuted,
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 32.dp),
                        textAlign = TextAlign.Center,
                    )
                }
            } else {
                items(cards, key = { it.path }) { card ->
                    val dismissState = rememberSwipeToDismissBoxState(
                        confirmValueChange = { value ->
                            when (value) {
                                SwipeToDismissBoxValue.StartToEnd -> {
                                    onArchiveCard(card)
                                    false
                                }
                                SwipeToDismissBoxValue.EndToStart -> {
                                    onTrashCard(card)
                                    true
                                }
                                SwipeToDismissBoxValue.Settled -> false
                            }
                        },
                    )
                    SwipeToDismissBox(
                        state = dismissState,
                        backgroundContent = {
                            val dir = dismissState.dismissDirection
                            val bgColor = when (dir) {
                                SwipeToDismissBoxValue.StartToEnd -> palette.statusSuccess.copy(alpha = 0.22f)
                                SwipeToDismissBoxValue.EndToStart -> palette.statusError.copy(alpha = 0.22f)
                                else -> Color.Transparent
                            }
                            Row(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .clip(FolioShapes.FeedCardShape)
                                    .background(bgColor)
                                    .padding(horizontal = 20.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = if (dir == SwipeToDismissBoxValue.StartToEnd) {
                                    Arrangement.Start
                                } else {
                                    Arrangement.End
                                },
                            ) {
                                if (dir == SwipeToDismissBoxValue.StartToEnd) {
                                    Icon(
                                        Icons.Rounded.Archive,
                                        contentDescription = "Archive",
                                        tint = palette.statusSuccess,
                                    )
                                } else if (dir == SwipeToDismissBoxValue.EndToStart) {
                                    Icon(
                                        Icons.Rounded.DeleteOutline,
                                        contentDescription = "Move to Trash",
                                        tint = palette.statusError,
                                    )
                                }
                            }
                        },
                    ) {
                        NoteSummaryCard(
                            palette = palette,
                            card = card,
                            onClick = { onOpenCard(card) },
                        )
                    }
                }
            }
        }
    }

    if (pendingSwipeUndo != null) {
        Surface(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(start = 16.dp, end = 96.dp, bottom = 20.dp),
            shape = FolioShapes.CardShape,
            color = palette.bgElevated,
            shadowElevation = 6.dp,
            border = BorderStroke(1.dp, palette.borderSubtle),
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = formatSwipeUndoLabel(pendingSwipeUndo),
                    style = MaterialTheme.typography.labelMedium,
                    color = palette.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                TextButton(onClick = onUndoSwipe) {
                    Text("UNDO", color = palette.accentPrimary, fontWeight = FontWeight.Bold)
                }
                IconButton(onClick = onDismissSwipeUndo, modifier = Modifier.size(28.dp)) {
                    Icon(Icons.Rounded.Close, contentDescription = "Dismiss", tint = palette.textSecondary, modifier = Modifier.size(16.dp))
                }
            }
        }
    }

    ExtendedFloatingActionButton(
        onClick = onNewNote,
        modifier = Modifier
            .align(Alignment.BottomEnd)
            .padding(end = 16.dp, bottom = 18.dp),
        containerColor = palette.accentPrimary,
        contentColor = palette.accentOnPrimary,
        shape = FolioShapes.CardShape,
        icon = { Icon(Icons.Rounded.Add, contentDescription = null) },
        text = { Text("New Note", fontWeight = FontWeight.SemiBold) },
    )
    }
}

@Composable
private fun TrashListView(
    palette: FolioPalette,
    trashItems: List<FolioTrashItem>,
    onBackToEditor: () -> Unit,
    onRestoreTrash: (String) -> Unit,
    onDeleteTrashForever: (String) -> Unit,
    onEmptyTrash: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val formatter = DateTimeFormatter.ofPattern("MMM d, HH:mm").withZone(ZoneId.systemDefault())
    Column(
        modifier = modifier
            .fillMaxSize()
            .background(palette.bgCanvas),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.bgChrome)
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBackToEditor) {
                Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back to editor", tint = palette.textPrimary)
            }
            Text(
                text = "Trash (${trashItems.size})",
                color = palette.textPrimary,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f),
            )
            if (trashItems.isNotEmpty()) {
                TextButton(onClick = onEmptyTrash) {
                    Text("Empty", color = Color(0xFFEF4444))
                }
            }
        }
        Text(
            text = "Items remain in Trash for 30 days before auto-purge.",
            color = palette.textMuted,
            style = MaterialTheme.typography.labelSmall,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (trashItems.isEmpty()) {
                item(key = "trash-empty") {
                    Text(
                        text = "Trash is empty.",
                        color = palette.textMuted,
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 32.dp),
                        textAlign = TextAlign.Center,
                    )
                }
            } else {
                items(trashItems, key = { it.id }) { item ->
                    val kindLabel = if (item.kind == FolioTrashKind.FOLDER) "Folder" else "Note"
                    val deletedLabel = runCatching {
                        formatter.format(Instant.ofEpochSecond(item.deletedAtEpochSecs.toLong()))
                    }.getOrDefault("Recently")
                    Surface(
                        modifier = Modifier.fillMaxWidth(),
                        shape = RoundedCornerShape(12.dp),
                        color = palette.bgChrome,
                        border = BorderStroke(1.dp, palette.borderHairline),
                    ) {
                        Column(
                            modifier = Modifier.padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = item.title,
                                    color = palette.textPrimary,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                Text(
                                    text = kindLabel,
                                    color = palette.textSecondary,
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                            Text(
                                text = "${item.originalRelPath} · $deletedLabel",
                                color = palette.textMuted,
                                style = MaterialTheme.typography.labelSmall,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FilterChip(
                                    selected = true,
                                    onClick = { onRestoreTrash(item.id) },
                                    label = { Text("Restore") },
                                    colors = FilterChipDefaults.filterChipColors(
                                        selectedContainerColor = palette.bgTabActive,
                                        selectedLabelColor = palette.accentPrimary,
                                    ),
                                )
                                TextButton(onClick = { onDeleteTrashForever(item.id) }) {
                                    Text("Delete Forever", color = Color(0xFFEF4444))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ActivityHeatmapCard(
    palette: FolioPalette,
    heatmap: FolioMonthHeatmap,
    selectedDateIso: String,
    onPrevMonth: () -> Unit,
    onNextMonth: () -> Unit,
    onSelectDate: (String) -> Unit,
) {
    val monthTitle = runCatching {
        Month.of(heatmap.month.toInt()).getDisplayName(JavaTextStyle.FULL, Locale.getDefault()) +
            " ${heatmap.year}"
    }.getOrDefault("${heatmap.year}-${heatmap.month}")

    Surface(
        modifier = Modifier.fillMaxWidth(),
        shape = FolioShapes.FeedCardShape,
        color = palette.bgCard,
        border = BorderStroke(1.dp, palette.borderSubtle),
    ) {
        Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onPrevMonth, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Rounded.ChevronLeft, contentDescription = "Previous month", tint = palette.textSecondary)
                }
                Text(
                    text = monthTitle,
                    color = palette.textPrimary,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.SemiBold,
                )
                IconButton(onClick = onNextMonth, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Rounded.ChevronRight, contentDescription = "Next month", tint = palette.textSecondary)
                }
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                listOf("S", "M", "T", "W", "T", "F", "S").forEach { d ->
                    Text(
                        text = d,
                        color = palette.textMuted,
                        style = MaterialTheme.typography.labelSmall,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            val pad = heatmap.firstWeekdaySun0.toInt()
            val totalSlots = pad + heatmap.days.size
            val rows = (totalSlots + 6) / 7
            for (r in 0 until rows) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (c in 0 until 7) {
                        val idx = r * 7 + c - pad
                        val day = heatmap.days.getOrNull(idx)
                        if (day == null) {
                            Spacer(modifier = Modifier.weight(1f).height(30.dp))
                        } else {
                            val selected = day.date == selectedDateIso
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .height(30.dp)
                                    .clip(RoundedCornerShape(7.dp))
                                    .background(heatmapCellColor(day, palette))
                                    .border(
                                        width = if (selected) 1.5.dp else 0.5.dp,
                                        color = if (selected) palette.accentPrimary else if (day.hasJournal) palette.borderHairline else Color.Transparent,
                                        shape = RoundedCornerShape(7.dp),
                                    )
                                    .clickable { onSelectDate(day.date) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = day.dayOfMonth.toString(),
                                    color = if (day.hasJournal || selected) palette.textPrimary else palette.textSecondary,
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NoteSummaryCard(
    palette: FolioPalette,
    card: FolioNoteCard,
    onClick: () -> Unit,
) {
    val moodEmoji = moodEmojiFor(card.mood)
    val accentBar = card.color?.let { noteColorToCompose(it) }
    Surface(
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
        shape = FolioShapes.FeedCardShape,
        color = palette.bgCard,
        border = BorderStroke(1.dp, palette.borderSubtle),
    ) {
        Row(modifier = Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
            if (accentBar != null) {
                Box(
                    modifier = Modifier
                        .width(4.dp)
                        .fillMaxHeight()
                        .background(accentBar),
                )
            }
            Column(
                modifier = Modifier
                    .weight(1f)
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = card.title,
                        color = palette.textPrimary,
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (card.locked) {
                            Icon(Icons.Rounded.Lock, contentDescription = "Locked", tint = palette.accentPrimary, modifier = Modifier.size(14.dp))
                        }
                        if (card.pinned) {
                            Icon(Icons.Rounded.PushPin, contentDescription = "Pinned", tint = palette.accentPrimary, modifier = Modifier.size(14.dp))
                        }
                        if (moodEmoji != null) {
                            Text(text = moodEmoji, fontSize = 14.sp)
                        }
                        if (card.isFavorited) {
                            Icon(Icons.Rounded.Star, contentDescription = null, tint = palette.accentPrimary, modifier = Modifier.size(15.dp))
                        }
                        if (card.hasMemoryImages) {
                            Icon(Icons.Rounded.Image, contentDescription = null, tint = palette.textSecondary, modifier = Modifier.size(15.dp))
                        }
                    }
                }
                if (card.snippet.isNotEmpty()) {
                    Text(
                        text = card.snippet,
                        color = palette.textSecondary,
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (card.tags.isNotEmpty() || card.weather != null || card.location != null) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        card.tags.take(3).forEach { tag ->
                            Text(
                                text = "#$tag",
                                color = palette.accentPrimary,
                                style = MaterialTheme.typography.labelSmall,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(palette.bgCanvas)
                                    .padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                        card.weather?.let { w ->
                            Text(
                                text = w,
                                color = palette.textSecondary,
                                style = MaterialTheme.typography.labelSmall,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(palette.bgCanvas)
                                    .padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                        card.location?.let { loc ->
                            Text(
                                text = loc,
                                color = palette.textMuted,
                                style = MaterialTheme.typography.labelSmall,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(palette.bgCanvas)
                                    .padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = card.journalDate ?: card.relativePath,
                        color = palette.textMuted,
                        style = MaterialTheme.typography.labelSmall,
                    )
                    Text(
                        text = "${card.wordCount} words",
                        color = palette.textMuted,
                        style = MaterialTheme.typography.labelSmall,
                    )
                }
            }
        }
    }
}
