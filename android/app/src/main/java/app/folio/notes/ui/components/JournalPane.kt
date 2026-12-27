package app.folio.notes.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Star
import androidx.compose.material.icons.outlined.StarBorder
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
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
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioFavoriteCategory
import uniffi.folio_ffi.FolioHighlightSpan
import uniffi.folio_ffi.FolioJournalState
import uniffi.folio_ffi.FolioWeekDay

private val MOOD_EMOJIS = listOf(
    1.toUByte() to "😞",
    2.toUByte() to "😕",
    3.toUByte() to "😐",
    4.toUByte() to "🙂",
    5.toUByte() to "🤩",
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun JournalPane(
    palette: FolioPalette,
    selectedDateIso: String,
    weekDays: List<FolioWeekDay>,
    journalState: FolioJournalState?,
    journalValue: TextFieldValue,
    journalSpans: List<FolioHighlightSpan>,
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
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(palette.bgCanvas),
    ) {
        // Week Strip Header (Sun - Sat)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.bgChrome)
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onPrevWeek),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.AutoMirrored.Outlined.KeyboardArrowLeft, contentDescription = "Previous week", tint = palette.textSecondary, modifier = Modifier.size(18.dp))
            }

            Row(
                modifier = Modifier
                    .weight(1f)
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                weekDays.forEach { day ->
                    val isSelected = day.isoDate == selectedDateIso
                    val bg = if (isSelected) palette.accentPrimary else palette.bgChrome
                    val dayTextColor = if (isSelected) Color.White else if (day.isToday) palette.accentPrimary else palette.textPrimary
                    val weekTextColor = if (isSelected) Color.White.copy(alpha = 0.85f) else palette.textSecondary
                    Column(
                        modifier = Modifier
                            .width(46.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(bg)
                            .clickable { onSelectDate(day.isoDate) }
                            .padding(vertical = 5.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(text = day.weekdayShort, color = weekTextColor, fontSize = 10.5.sp)
                        Text(text = day.dayNum.toString(), color = dayTextColor, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(modifier = Modifier.height(2.dp))
                        if (day.hasJournal) {
                            val moodEmoji = day.mood?.let { sc -> MOOD_EMOJIS.firstOrNull { it.first == sc }?.second }
                            if (moodEmoji != null) {
                                Text(text = moodEmoji, fontSize = 9.sp)
                            } else {
                                Box(
                                    modifier = Modifier
                                        .size(4.dp)
                                        .clip(CircleShape)
                                        .background(if (isSelected) Color.White else palette.accentPrimary),
                                )
                            }
                        } else {
                            Spacer(modifier = Modifier.height(4.dp))
                        }
                    }
                }
            }

            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onNextWeek),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, contentDescription = "Next week", tint = palette.textSecondary, modifier = Modifier.size(18.dp))
            }

            if (journalState?.isToday != true) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(palette.bgTabActive)
                        .border(1.dp, palette.borderHairline, RoundedCornerShape(6.dp))
                        .clickable(onClick = onJumpToday)
                        .padding(horizontal = 8.dp, vertical = 5.dp),
                ) {
                    Text(text = "Today", color = palette.accentPrimary, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
                }
            }
        }
        HorizontalDivider(color = palette.borderHairline)

        // Date heading + Mood selector + Favorite category picker
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = journalState?.heading ?: selectedDateIso,
                        color = palette.textPrimary,
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    if (journalState?.isToday == true) {
                        Text(
                            text = "Today",
                            color = palette.accentPrimary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }

                // Favorite button + category picker
                val isFav = journalState?.isFavorited == true
                val cats = journalState?.favoritedCategories.orEmpty()
                Box {
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(7.dp))
                            .background(palette.bgTabActive)
                            .border(1.dp, palette.borderHairline, RoundedCornerShape(7.dp))
                            .clickable(onClick = onToggleFavPicker)
                            .padding(horizontal = 8.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = if (isFav) Icons.Outlined.Star else Icons.Outlined.StarBorder,
                            contentDescription = "Favorite journal",
                            tint = if (isFav) palette.accentPrimary else palette.textSecondary,
                            modifier = Modifier.size(16.dp).clickable(onClick = onToggleFavoriteDefault),
                        )
                        Text(
                            text = if (cats.isEmpty()) "Favorite" else cats.first(),
                            color = if (isFav) palette.accentPrimary else palette.textSecondary,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }

                    DropdownMenu(
                        expanded = favPickerOpen,
                        onDismissRequest = onToggleFavPicker,
                        modifier = Modifier.background(palette.bgChrome),
                    ) {
                        val allCategoryNames = (listOf("Default") + favoriteCategories.map { it.name }).distinct()
                        allCategoryNames.forEach { catName ->
                            val selected = catName in cats
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = (if (selected) "✓ " else "   ") + catName,
                                        color = if (selected) palette.accentPrimary else palette.textPrimary,
                                        fontSize = 13.sp,
                                    )
                                },
                                onClick = {
                                    onToggleFavPicker()
                                    onToggleFavoriteCategory(catName)
                                },
                            )
                        }
                    }
                }
            }

            // Dedicated top Mood section (never duplicated in editor body)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.bgChrome)
                        .border(1.dp, palette.borderHairline, RoundedCornerShape(8.dp))
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = "Mood",
                        color = palette.textSecondary,
                        fontSize = 11.5.sp,
                        modifier = Modifier.padding(horizontal = 4.dp),
                    )
                    MOOD_EMOJIS.forEach { (score, emoji) ->
                        val active = journalState?.mood == score
                        Box(
                            modifier = Modifier
                                .size(32.dp)
                                .clip(RoundedCornerShape(6.dp))
                                .background(if (active) palette.bgTabActive else Color.Transparent)
                                .then(
                                    if (active) Modifier.border(1.5.dp, palette.accentPrimary, RoundedCornerShape(6.dp))
                                    else Modifier,
                                )
                                .clickable { onSelectMood(score) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(text = emoji, fontSize = 16.sp)
                        }
                    }
                }
            }
        }

        // Empty-state dashed card OR auto-saving Markdown editor
        if (journalState?.exists != true) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                contentAlignment = Alignment.TopCenter,
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(210.dp)
                        .clip(RoundedCornerShape(12.dp)),
                    contentAlignment = Alignment.Center,
                ) {
                    val strokeColor = palette.borderHairline
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawRoundRect(
                            color = strokeColor,
                            cornerRadius = CornerRadius(12.dp.toPx()),
                            style = Stroke(
                                width = 1.4.dp.toPx(),
                                pathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 10f), 0f),
                            ),
                        )
                    }
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(42.dp)
                                .clip(CircleShape)
                                .background(palette.bgTabActive),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Outlined.CalendarMonth, contentDescription = null, tint = palette.textSecondary, modifier = Modifier.size(22.dp))
                        }
                        Text(text = "No Journal", color = palette.textSecondary, fontSize = 14.sp)
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(palette.accentPrimary)
                                .clickable(onClick = onCreateJournal)
                                .padding(horizontal = 18.dp, vertical = 9.dp),
                        ) {
                            Text(
                                text = "Create Daily Journal",
                                color = Color.White,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            }
        } else {
            MarkdownEditorPane(
                palette = palette,
                value = journalValue,
                spans = journalSpans,
                placeholder = "Start writing today's journal…",
                modifier = Modifier.weight(1f),
                onValueChange = onJournalTextChange,
            )
        }
    }
}
