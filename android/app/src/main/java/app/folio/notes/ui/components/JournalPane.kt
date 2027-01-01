package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronLeft
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.StarBorder
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.LiveCursorState
import app.folio.notes.rich.RichBlockView
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioFavoriteCategory
import uniffi.folio_ffi.FolioHighlightSpan
import uniffi.folio_ffi.FolioJournalState
import uniffi.folio_ffi.FolioLiveEnhancements
import uniffi.folio_ffi.FolioWeekDay

private val MOOD_EMOJIS = listOf(
    1.toUByte() to "😞",
    2.toUByte() to "😕",
    3.toUByte() to "😐",
    4.toUByte() to "🙂",
    5.toUByte() to "🤩",
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun JournalPane(
    palette: FolioPalette,
    selectedDateIso: String,
    weekDays: List<FolioWeekDay>,
    journalState: FolioJournalState?,
    journalValue: TextFieldValue,
    journalSpans: List<FolioHighlightSpan>,
    rawMode: Boolean,
    journalRichBlocks: List<RichBlockView>,
    liveCursor: LiveCursorState?,
    defaultFontSize: Float,
    defaultFontFamily: String,
    favoriteCategories: List<FolioFavoriteCategory>,
    favPickerOpen: Boolean,
    onPrevWeek: () -> Unit,
    onNextWeek: () -> Unit,
    onSelectDate: (String) -> Unit,
    onJumpToday: () -> Unit,
    onCreateJournal: () -> Unit,
    onSelectMood: (UByte) -> Unit,
    onToggleFavoriteDefault: () -> Unit,
    onToggleFavPicker: () -> Unit,
    onToggleFavoriteCategory: (String) -> Unit,
    onJournalTextChange: (TextFieldValue) -> Unit,
    onLiveBlockValueChange: (RichBlockView, TextFieldValue) -> Unit,
    onImageClick: (RichBlockView) -> Unit,
    onImageDragX: (RichBlockView, Int) -> Unit,
    onImageResize: (RichBlockView, Int) -> Unit,
    onImageRemove: (RichBlockView) -> Unit,
    resolveAssetPath: (String) -> String?,
    liveEnhancements: FolioLiveEnhancements = FolioLiveEnhancements(emptyList(), emptyList()),
    onToggleChecklist: (Int) -> Unit = {},
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bgCanvas),
    ) {
        // Material 3 Responsive Week Strip (Sun-Sat always fit with equal weight, no clipping)
        Surface(
            modifier = Modifier.fillMaxWidth(),
            color = palette.bgChrome,
            tonalElevation = 0.dp,
        ) {
            Column {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 4.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(
                        onClick = onPrevWeek,
                        modifier = Modifier.size(36.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.ChevronLeft,
                            contentDescription = "Previous week",
                            tint = palette.textSecondary,
                        )
                    }

                    Row(
                        modifier = Modifier.weight(1f),
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        weekDays.forEach { day ->
                            val isSelected = day.isoDate == selectedDateIso
                            val bg = when {
                                isSelected -> palette.accentPrimary
                                day.isToday -> palette.accentPrimary.copy(alpha = 0.12f)
                                else -> Color.Transparent
                            }
                            val dayColor = when {
                                isSelected -> if (palette.isDark) Color(0xFF0A111F) else Color.White
                                day.isToday -> palette.accentPrimary
                                else -> palette.textPrimary
                            }
                            val weekColor = when {
                                isSelected -> if (palette.isDark) Color(0xFF0A111F).copy(alpha = 0.8f) else Color.White.copy(alpha = 0.88f)
                                else -> palette.textSecondary
                            }

                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(bg)
                                    .clickable { onSelectDate(day.isoDate) }
                                    .padding(vertical = 8.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(3.dp),
                            ) {
                                Text(
                                    text = day.weekdayShort,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = weekColor,
                                    maxLines = 1,
                                )
                                Text(
                                    text = day.dayNum.toString(),
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = if (isSelected || day.isToday) FontWeight.Bold else FontWeight.Medium,
                                    color = dayColor,
                                )
                                Box(
                                    modifier = Modifier.height(14.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (day.hasJournal) {
                                        val moodEmoji = day.mood?.let { sc -> MOOD_EMOJIS.firstOrNull { it.first == sc }?.second }
                                        if (moodEmoji != null) {
                                            Text(text = moodEmoji, fontSize = 10.sp)
                                        } else {
                                            Box(
                                                modifier = Modifier
                                                    .size(5.dp)
                                                    .clip(CircleShape)
                                                    .background(
                                                        if (isSelected) dayColor else palette.accentPrimary,
                                                    ),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }

                    IconButton(
                        onClick = onNextWeek,
                        modifier = Modifier.size(36.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.ChevronRight,
                            contentDescription = "Next week",
                            tint = palette.textSecondary,
                        )
                    }
                }
                HorizontalDivider(thickness = 1.dp, color = palette.borderHairline)
            }
        }

        // Date Header + Favorite FilterChip + Dedicated Material Mood Pill Card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = journalState?.heading ?: selectedDateIso,
                        style = MaterialTheme.typography.headlineSmall,
                        color = palette.textPrimary,
                    )
                    if (journalState?.isToday == true) {
                        Surface(
                            shape = RoundedCornerShape(50),
                            color = palette.accentPrimary.copy(alpha = 0.14f),
                        ) {
                            Text(
                                text = "Today",
                                style = MaterialTheme.typography.labelSmall,
                                color = palette.accentPrimary,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                            )
                        }
                    } else {
                        TextButton(
                            onClick = onJumpToday,
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                        ) {
                            Text(
                                text = "Jump Today",
                                style = MaterialTheme.typography.labelMedium,
                                color = palette.accentPrimary,
                            )
                        }
                    }
                }

                val isFav = journalState?.isFavorited == true
                val cats = journalState?.favoritedCategories.orEmpty()
                FilterChip(
                    selected = isFav,
                    onClick = onToggleFavPicker,
                    label = {
                        Text(
                            text = if (cats.isEmpty()) "Favorite" else cats.first(),
                            style = MaterialTheme.typography.labelMedium,
                        )
                    },
                    leadingIcon = {
                        Icon(
                            imageVector = if (isFav) Icons.Rounded.Star else Icons.Rounded.StarBorder,
                            contentDescription = "Favorite journal",
                            modifier = Modifier
                                .size(18.dp)
                                .clickable(onClick = onToggleFavoriteDefault),
                        )
                    },
                    colors = FilterChipDefaults.filterChipColors(
                        containerColor = palette.bgChrome,
                        labelColor = palette.textSecondary,
                        iconColor = palette.textSecondary,
                        selectedContainerColor = palette.accentPrimary.copy(alpha = 0.16f),
                        selectedLabelColor = palette.accentPrimary,
                        selectedLeadingIconColor = palette.accentPrimary,
                    ),
                    border = FilterChipDefaults.filterChipBorder(
                        enabled = true,
                        selected = isFav,
                        borderColor = palette.borderHairline,
                        selectedBorderColor = palette.accentPrimary,
                    ),
                )
            }

            // Dedicated Material Mood Card (top-level metadata, synced via YAML frontmatter)
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(16.dp),
                color = palette.bgChrome,
                border = BorderStroke(1.dp, palette.borderHairline),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = "Mood",
                        style = MaterialTheme.typography.labelLarge,
                        color = palette.textSecondary,
                    )
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        MOOD_EMOJIS.forEach { (score, emoji) ->
                            val active = journalState?.mood == score
                            Box(
                                modifier = Modifier
                                    .size(40.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(
                                        if (active) palette.accentPrimary.copy(alpha = 0.18f) else Color.Transparent,
                                    )
                                    .then(
                                        if (active) {
                                            Modifier.border(
                                                1.5.dp,
                                                palette.accentPrimary,
                                                RoundedCornerShape(12.dp),
                                            )
                                        } else {
                                            Modifier
                                        },
                                    )
                                    .clickable { onSelectMood(score) },
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(text = emoji, fontSize = 20.sp)
                            }
                        }
                    }
                }
            }
        }

        // Empty-state dashed Material card OR Markdown editor
        if (journalState?.exists != true) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp),
                contentAlignment = Alignment.TopCenter,
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(230.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(palette.bgChrome.copy(alpha = 0.45f)),
                    contentAlignment = Alignment.Center,
                ) {
                    val strokeColor = palette.borderHairline
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawRoundRect(
                            color = strokeColor,
                            cornerRadius = CornerRadius(20.dp.toPx()),
                            style = Stroke(
                                width = 1.5.dp.toPx(),
                                pathEffect = PathEffect.dashPathEffect(floatArrayOf(16f, 12f), 0f),
                            ),
                        )
                    }
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                        modifier = Modifier.padding(24.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(52.dp)
                                .clip(CircleShape)
                                .background(palette.bgTabActive),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.CalendarMonth,
                                contentDescription = null,
                                tint = palette.accentPrimary,
                                modifier = Modifier.size(26.dp),
                            )
                        }
                        Text(
                            text = "No Journal for ${journalState?.heading ?: selectedDateIso}",
                            style = MaterialTheme.typography.titleSmall,
                            color = palette.textSecondary,
                        )
                        Button(
                            onClick = onCreateJournal,
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.accentPrimary,
                                contentColor = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                            ),
                            contentPadding = PaddingValues(horizontal = 22.dp, vertical = 12.dp),
                        ) {
                            Text(
                                text = "Create Daily Journal",
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    }
                }
            }
        } else if (rawMode) {
            MarkdownEditorPane(
                palette = palette,
                value = journalValue,
                spans = journalSpans,
                placeholder = "Start writing today's journal…",
                modifier = Modifier.weight(1f),
                onValueChange = onJournalTextChange,
            )
        } else {
            LiveMarkdownEditor(
                palette = palette,
                rawText = journalValue.text,
                blocks = journalRichBlocks,
                liveCursor = liveCursor,
                defaultFontSize = defaultFontSize,
                defaultFontFamily = defaultFontFamily,
                notePath = journalState?.filePath,
                placeholder = "Start writing today's journal…",
                modifier = Modifier.weight(1f),
                onBlockValueChange = onLiveBlockValueChange,
                onImageClick = onImageClick,
                onImageDragX = onImageDragX,
                onImageResize = onImageResize,
                onImageRemove = onImageRemove,
                resolveAssetPath = resolveAssetPath,
                enhancements = liveEnhancements,
                onToggleChecklist = onToggleChecklist,
            )
        }
    }

    if (favPickerOpen) {
        val selectedCats = journalState?.favoritedCategories.orEmpty()
        val allCategoryNames = (listOf("Default") + favoriteCategories.map { it.name }).distinct()
        ModalBottomSheet(
            onDismissRequest = onToggleFavPicker,
            containerColor = palette.bgChrome,
            contentColor = palette.textPrimary,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 24.dp),
            ) {
                Text(
                    text = "Favorite Categories",
                    style = MaterialTheme.typography.titleMedium,
                    color = palette.textPrimary,
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
                )
                HorizontalDivider(color = palette.borderHairline)
                allCategoryNames.forEach { catName ->
                    val checked = catName in selectedCats
                    ListItem(
                        headlineContent = {
                            Text(
                                text = catName,
                                style = MaterialTheme.typography.bodyLarge,
                                color = if (checked) palette.accentPrimary else palette.textPrimary,
                                fontWeight = if (checked) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        },
                        trailingContent = {
                            if (checked) {
                                Icon(
                                    imageVector = Icons.Rounded.Check,
                                    contentDescription = "Selected",
                                    tint = palette.accentPrimary,
                                )
                            }
                        },
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                        modifier = Modifier.clickable {
                            onToggleFavPicker()
                            onToggleFavoriteCategory(catName)
                        },
                    )
                }
            }
        }
    }
}
