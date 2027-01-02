package app.folio.notes.ui.components

import android.graphics.BitmapFactory
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.OpenInNew
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.ZoomIn
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import app.folio.notes.ui.theme.FolioMotion
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.folio_ffi.FolioMemoryGalleryItem
import uniffi.folio_ffi.FolioMoodInsights
import java.io.File

fun computeDistributionFillFraction(count: UInt, maxCount: UInt): Float =
    if (count == 0u) {
        0f
    } else {
        (count.toFloat() / maxCount.coerceAtLeast(1u).toFloat()).coerceIn(0.06f, 1f)
    }

fun computeZoomToggleTarget(currentScale: Float): Float =
    if (currentScale > 1.2f) 1f else 2.2f

private fun moodColor(score: UByte): Color = when (score.toInt()) {
    1 -> Color(0xFFEF4444)
    2 -> Color(0xFFF97316)
    3 -> Color(0xFFEAB308)
    4 -> Color(0xFF22C55E)
    else -> Color(0xFF3B82F6)
}

private fun emojiForScore(score: UByte): String = when (score.toInt()) {
    1 -> "😞"
    2 -> "😕"
    3 -> "😐"
    4 -> "🙂"
    else -> "🤩"
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MoodInsightsScreen(
    palette: FolioPalette,
    windowDays: UInt?,
    insights: FolioMoodInsights,
    onSelectWindow: (UInt?) -> Unit,
    onOpenNoteRel: (String) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bgCanvas)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "Mood Insights & Streaks",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
            color = palette.textPrimary,
        )

        MoodInsightsBody(
            palette = palette,
            windowDays = windowDays,
            insights = insights,
            onSelectWindow = onSelectWindow,
            onOpenNoteRel = onOpenNoteRel,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MoodInsightsDialog(
    palette: FolioPalette,
    windowDays: UInt?,
    insights: FolioMoodInsights,
    onSelectWindow: (UInt?) -> Unit,
    onOpenNoteRel: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .height(600.dp),
            shape = RoundedCornerShape(18.dp),
            color = palette.bgChrome,
            border = BorderStroke(1.dp, palette.borderHairline),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Mood Insights & Streaks",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = palette.textPrimary,
                    )
                    IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                        Icon(Icons.Rounded.Close, contentDescription = "Close", tint = palette.textSecondary)
                    }
                }

                MoodInsightsBody(
                    palette = palette,
                    windowDays = windowDays,
                    insights = insights,
                    onSelectWindow = onSelectWindow,
                    onOpenNoteRel = onOpenNoteRel,
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MoodInsightsBody(
    palette: FolioPalette,
    windowDays: UInt?,
    insights: FolioMoodInsights,
    onSelectWindow: (UInt?) -> Unit,
    onOpenNoteRel: (String) -> Unit,
) {

                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(
                        "7 Days" to 7u,
                        "30 Days" to 30u,
                        "All Time" to null,
                    ).forEach { (label, w) ->
                        val selected = windowDays == w
                        FilterChip(
                            selected = selected,
                            onClick = { onSelectWindow(w) },
                            label = { Text(label) },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = palette.bgTabActive,
                                selectedLabelColor = palette.accentPrimary,
                            ),
                        )
                    }
                }

                val avgLabel = if (insights.totalRatedEntries == 0u) {
                    "—"
                } else {
                    val avg = insights.averageMoodX100.toInt()
                    "%d.%02d".format(avg / 100, avg % 100)
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    InsightStatTile("Entries", "${insights.totalRatedEntries}", palette, Modifier.weight(1f))
                    InsightStatTile("Avg Mood", avgLabel, palette, Modifier.weight(1f))
                    InsightStatTile("Streak", "${insights.currentStreakDays}d", palette, Modifier.weight(1f))
                    InsightStatTile("Best", "${insights.longestStreakDays}d", palette, Modifier.weight(1f))
                }

                Text("Mood Distribution", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                val maxBucket = (insights.distribution.maxOfOrNull { it.count.toInt() } ?: 1).coerceAtLeast(1).toUInt()
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    insights.distribution.forEach { bucket ->
                        val targetFraction = computeDistributionFillFraction(bucket.count, maxBucket)
                        val animatedFraction by animateFloatAsState(
                            targetValue = targetFraction,
                            animationSpec = FolioMotion.defaultSpatial(),
                            label = "mood-bar-${bucket.score}",
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(emojiForScore(bucket.score), modifier = Modifier.width(26.dp))
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .height(10.dp)
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(palette.bgCard),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxHeight()
                                        .fillMaxWidth(animatedFraction)
                                        .clip(RoundedCornerShape(5.dp))
                                        .background(moodColor(bucket.score)),
                                )
                            }
                            Text("${bucket.count}", style = MaterialTheme.typography.labelSmall, color = palette.textSecondary)
                        }
                    }
                }

                if (insights.weatherBreakdown.isNotEmpty()) {
                    Text("Weather Context", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        insights.weatherBreakdown.forEach { w ->
                            val avg = w.averageMoodX100.toInt()
                            Surface(
                                shape = RoundedCornerShape(8.dp),
                                color = palette.bgCanvas,
                                border = BorderStroke(1.dp, palette.borderHairline),
                            ) {
                                Text(
                                    text = "${w.weather} · ${w.entryCount}d · ★ ${avg / 100}.%02d".format(avg % 100),
                                    style = MaterialTheme.typography.labelSmall,
                                    color = palette.textSecondary,
                                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                )
                            }
                        }
                    }
                }

                if (insights.trend.isNotEmpty()) {
                    Text("Recent Check-ins", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        insights.trend.reversed().take(8).forEach { pt ->
                            Surface(
                                onClick = { onOpenNoteRel(pt.noteRelPath) },
                                modifier = Modifier.fillMaxWidth(),
                                shape = RoundedCornerShape(8.dp),
                                color = palette.bgCanvas,
                                border = BorderStroke(1.dp, palette.borderHairline),
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                        Text(emojiForScore(pt.mood))
                                        Text(pt.date, style = MaterialTheme.typography.bodySmall, color = palette.textPrimary)
                                    }
                                    Text(pt.weather.orEmpty(), style = MaterialTheme.typography.labelSmall, color = palette.textMuted)
                                }
                            }
                        }
                    }
                }
}

@Composable
private fun InsightStatTile(
    label: String,
    value: String,
    palette: FolioPalette,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        shape = FolioShapes.CardShape,
        color = palette.bgCard,
        border = BorderStroke(1.dp, palette.borderSubtle),
    ) {
        Column(modifier = Modifier.padding(8.dp)) {
            Text(label, style = MaterialTheme.typography.labelSmall, color = palette.textMuted)
            Text(value, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, color = palette.textPrimary)
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun MemoryGalleryScreen(
    palette: FolioPalette,
    items: List<FolioMemoryGalleryItem>,
    filter: String,
    lightboxIndex: Int?,
    onBack: () -> Unit,
    onFilterChange: (String) -> Unit,
    onOpenLightbox: (Int) -> Unit,
    onCloseLightbox: () -> Unit,
    onStepLightbox: (Int) -> Unit,
    onOpenParent: (FolioMemoryGalleryItem) -> Unit,
    onShareImage: (FolioMemoryGalleryItem) -> Unit,
    onSaveImage: (FolioMemoryGalleryItem) -> Unit,
    modifier: Modifier = Modifier,
) {
    var tileMenuIndex by remember(items, filter) { mutableStateOf<Int?>(null) }
    val filtered = remember(items, filter) {
        val needle = filter.trim().lowercase()
        if (needle.isEmpty()) items else items.filter {
            it.alt.lowercase().contains(needle) ||
                (it.parentTitle?.lowercase()?.contains(needle) == true) ||
                (it.journalDate?.lowercase()?.contains(needle) == true)
        }
    }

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
            IconButton(onClick = onBack) {
                Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back", tint = palette.textPrimary)
            }
            Text(
                text = "Memory Gallery (${filtered.size})",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                color = palette.textPrimary,
                modifier = Modifier.weight(1f),
            )
        }

        OutlinedTextField(
            value = filter,
            onValueChange = onFilterChange,
            placeholder = { Text("Filter by caption, note title, or date…") },
            singleLine = true,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 8.dp),
        )

        if (filtered.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("No memory photos yet.", color = palette.textMuted)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                contentPadding = PaddingValues(14.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxSize(),
            ) {
                itemsIndexed(filtered, key = { _, it -> it.imagePath }) { index, item ->
                    val bmp by produceState<ImageBitmap?>(initialValue = null, item.imagePath) {
                        value = withContext(Dispatchers.IO) { decodeSampledBitmap(item.imagePath, 420) }
                    }
                    Box {
                        Surface(
                            shape = FolioShapes.FeedCardShape,
                            color = palette.bgCard,
                            border = BorderStroke(1.dp, palette.borderSubtle),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(FolioShapes.FeedCardShape)
                                .combinedClickable(
                                    onClick = { onOpenLightbox(index) },
                                    onLongClick = { tileMenuIndex = index },
                                ),
                        ) {
                            Column {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(130.dp)
                                        .background(palette.bgCanvas),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (bmp != null) {
                                        Image(
                                            bitmap = bmp!!,
                                            contentDescription = item.alt,
                                            contentScale = ContentScale.Crop,
                                            modifier = Modifier.fillMaxSize(),
                                        )
                                    } else {
                                        Text("Loading…", color = palette.textMuted, style = MaterialTheme.typography.labelSmall)
                                    }
                                }
                                Column(modifier = Modifier.padding(8.dp)) {
                                    Text(
                                        text = item.alt,
                                        color = palette.textPrimary,
                                        style = MaterialTheme.typography.labelMedium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = item.journalDate ?: item.parentTitle ?: "Unlinked asset",
                                        color = palette.textMuted,
                                        style = MaterialTheme.typography.labelSmall,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }
                        DropdownMenu(
                            expanded = tileMenuIndex == index,
                            onDismissRequest = { tileMenuIndex = null },
                        ) {
                            if (item.parentPath != null) {
                                DropdownMenuItem(
                                    text = { Text(galleryParentActionLabel(item)) },
                                    leadingIcon = { Icon(Icons.AutoMirrored.Rounded.OpenInNew, contentDescription = null) },
                                    onClick = {
                                        tileMenuIndex = null
                                        onOpenParent(item)
                                    },
                                )
                            }
                            DropdownMenuItem(
                                text = { Text("Share Image") },
                                leadingIcon = { Icon(Icons.Rounded.Share, contentDescription = null) },
                                onClick = {
                                    tileMenuIndex = null
                                    onShareImage(item)
                                },
                            )
                            DropdownMenuItem(
                                text = { Text("Save to Device") },
                                leadingIcon = { Icon(Icons.Rounded.Download, contentDescription = null) },
                                onClick = {
                                    tileMenuIndex = null
                                    onSaveImage(item)
                                },
                            )
                        }
                    }
                }
            }
        }
    }

    val activeItem = lightboxIndex?.let { filtered.getOrNull(it) }
    if (activeItem != null) {
        var zoomScale by remember(activeItem.imagePath) { mutableFloatStateOf(1f) }
        val fullBmp by produceState<ImageBitmap?>(initialValue = null, activeItem.imagePath) {
            value = withContext(Dispatchers.IO) { decodeSampledBitmap(activeItem.imagePath, 1600) }
        }
        Dialog(
            onDismissRequest = onCloseLightbox,
            properties = DialogProperties(usePlatformDefaultWidth = false),
        ) {
            Surface(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(16.dp),
                shape = FolioShapes.FeedCardShape,
                color = palette.bgElevated,
            ) {
                Column(modifier = Modifier.fillMaxSize().padding(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(activeItem.alt, color = palette.textPrimary, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(activeItem.journalDate ?: activeItem.parentTitle ?: "Unlinked asset", color = palette.textMuted, style = MaterialTheme.typography.labelSmall)
                        }
                        Row {
                            IconButton(onClick = { zoomScale = computeZoomToggleTarget(zoomScale) }) {
                                Icon(Icons.Rounded.ZoomIn, contentDescription = "Toggle zoom", tint = palette.textPrimary)
                            }
                            IconButton(onClick = { onStepLightbox(-1) }) {
                                Icon(Icons.Rounded.ChevronLeft, contentDescription = "Previous", tint = palette.textPrimary)
                            }
                            IconButton(onClick = { onStepLightbox(1) }) {
                                Icon(Icons.Rounded.ChevronRight, contentDescription = "Next", tint = palette.textPrimary)
                            }
                            var lightboxMenuOpen by remember(activeItem.imagePath) { mutableStateOf(false) }
                            Box {
                                IconButton(onClick = { lightboxMenuOpen = true }) {
                                    Icon(Icons.Rounded.MoreVert, contentDescription = "Image actions", tint = palette.textPrimary)
                                }
                                DropdownMenu(
                                    expanded = lightboxMenuOpen,
                                    onDismissRequest = { lightboxMenuOpen = false },
                                ) {
                                    if (activeItem.parentPath != null) {
                                        DropdownMenuItem(
                                            text = { Text(galleryParentActionLabel(activeItem)) },
                                            leadingIcon = { Icon(Icons.AutoMirrored.Rounded.OpenInNew, contentDescription = null) },
                                            onClick = {
                                                lightboxMenuOpen = false
                                                onOpenParent(activeItem)
                                            },
                                        )
                                    }
                                    DropdownMenuItem(
                                        text = { Text("Share Image") },
                                        leadingIcon = { Icon(Icons.Rounded.Share, contentDescription = null) },
                                        onClick = {
                                            lightboxMenuOpen = false
                                            onShareImage(activeItem)
                                        },
                                    )
                                    DropdownMenuItem(
                                        text = { Text("Save to Device") },
                                        leadingIcon = { Icon(Icons.Rounded.Download, contentDescription = null) },
                                        onClick = {
                                            lightboxMenuOpen = false
                                            onSaveImage(activeItem)
                                        },
                                    )
                                }
                            }
                            IconButton(onClick = onCloseLightbox) {
                                Icon(Icons.Rounded.Close, contentDescription = "Close", tint = palette.textPrimary)
                            }
                        }
                    }
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .clip(FolioShapes.CardShape)
                            .background(palette.bgCanvas)
                            .pointerInput(activeItem.imagePath) {
                                detectTransformGestures { _, _, zoom, _ ->
                                    zoomScale = (zoomScale * zoom).coerceIn(1f, 4f)
                                }
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (fullBmp != null) {
                            Image(
                                bitmap = fullBmp!!,
                                contentDescription = activeItem.alt,
                                contentScale = ContentScale.Fit,
                                modifier = Modifier
                                    .fillMaxSize()
                                    .graphicsLayer(scaleX = zoomScale, scaleY = zoomScale),
                            )
                        }
                    }
                }
            }
        }
    }
}

private fun decodeSampledBitmap(path: String, maxEdge: Int): ImageBitmap? {
    val file = File(path)
    if (!file.isFile) return null
    val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.absolutePath, opts)
    var sample = 1
    while (opts.outWidth / sample > maxEdge || opts.outHeight / sample > maxEdge) {
        sample *= 2
    }
    val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sample }
    return BitmapFactory.decodeFile(file.absolutePath, decodeOpts)?.asImageBitmap()
}

fun galleryParentActionLabel(item: FolioMemoryGalleryItem): String =
    if (item.isJournal) "Open Journal" else "Open Note"

fun galleryShareMimeType(path: String): String = when (path.substringAfterLast('.', "").lowercase()) {
    "jpg", "jpeg" -> "image/jpeg"
    "webp" -> "image/webp"
    "gif" -> "image/gif"
    "png" -> "image/png"
    else -> "image/*"
}
