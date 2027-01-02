package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.Close
import androidx.compose.ui.platform.LocalContext
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes
import uniffi.folio_ffi.FolioDiffHunk
import uniffi.folio_ffi.FolioDiffLineKind
import uniffi.folio_ffi.FolioFavoriteCategory
import uniffi.folio_ffi.FolioHistoryRevision
import uniffi.folio_ffi.FolioNoteColor
import uniffi.folio_ffi.FolioNoteMetadata
import uniffi.folio_ffi.FolioNoteMetadataPatch
import uniffi.folio_ffi.FolioNoteRelations
import uniffi.folio_ffi.FolioTextStats
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun NotePropertiesSheet(
    palette: FolioPalette,
    title: String,
    pathLabel: String,
    stats: FolioTextStats,
    metadata: FolioNoteMetadata,
    activeCategories: List<String>,
    allCategories: List<FolioFavoriteCategory>,
    canMoveToTrash: Boolean,
    relations: FolioNoteRelations,
    revisions: List<FolioHistoryRevision>,
    selectedRevisionId: String?,
    diffHunks: List<FolioDiffHunk>,
    onPatchMetadata: (FolioNoteMetadataPatch) -> Unit,
    onToggleFavoriteCategory: (String) -> Unit,
    onMoveToTrash: () -> Unit,
    onOpenLinkedPath: (String) -> Unit,
    onSelectRevision: (String) -> Unit,
    onRestoreRevision: (String) -> Unit,
    onExportMarkdown: () -> Unit = {},
    onExportHtml: () -> Unit = {},
    onExportZip: () -> Unit = {},
    onDismiss: () -> Unit,
) {
    val categoryNames = (listOf("Default") + allCategories.map { it.name }).distinct()
    var tagInput by remember(pathLabel) { mutableStateOf("") }
    var weatherInput by remember(pathLabel, metadata.weather) { mutableStateOf(metadata.weather.orEmpty()) }
    var locationInput by remember(pathLabel, metadata.location) { mutableStateOf(metadata.location.orEmpty()) }
    var reminderInput by remember(pathLabel, metadata.reminder) { mutableStateOf(metadata.reminder.orEmpty()) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        shape = FolioShapes.SheetShape,
        containerColor = palette.bgElevated,
        contentColor = palette.textPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                text = "Properties",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
                color = palette.textPrimary,
            )

            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = FolioShapes.CardShape,
                color = palette.bgCard,
                border = BorderStroke(1.dp, palette.borderSubtle),
            ) {
                Column(
                    modifier = Modifier.padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(title, color = palette.textPrimary, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
                    Text(pathLabel, color = palette.textMuted, style = MaterialTheme.typography.labelSmall)
                    Text(
                        text = "${stats.words} words · ${stats.chars} chars · ${stats.linesCount} lines",
                        color = palette.textSecondary,
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                    metadata.mood?.let { m ->
                        Text(
                            text = "Mood rating: ${m.toInt()}/5",
                            color = palette.accentPrimary,
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                }
            }

            // Pin & Archive toggles
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                FilterChip(
                    selected = metadata.pinned,
                    onClick = { onPatchMetadata(emptyMetadataPatch(pinned = !metadata.pinned)) },
                    label = { Text(if (metadata.pinned) "Pinned" else "Pin to Top") },
                    modifier = Modifier.weight(1f),
                    colors = FilterChipDefaults.filterChipColors(
                        selectedContainerColor = palette.bgTabActive,
                        selectedLabelColor = palette.accentPrimary,
                        containerColor = palette.bgCanvas,
                        labelColor = palette.textPrimary,
                    ),
                )
                FilterChip(
                    selected = metadata.archived,
                    onClick = { onPatchMetadata(emptyMetadataPatch(archived = !metadata.archived)) },
                    label = { Text(if (metadata.archived) "Archived" else "Archive") },
                    modifier = Modifier.weight(1f),
                    colors = FilterChipDefaults.filterChipColors(
                        selectedContainerColor = palette.bgTabActive,
                        selectedLabelColor = palette.accentPrimary,
                        containerColor = palette.bgCanvas,
                        labelColor = palette.textPrimary,
                    ),
                )
            }

            // 8-color ColorLabel picker
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Color Label", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    FolioNoteColor.entries.forEach { c ->
                        val selected = metadata.color == c
                        Box(
                            modifier = Modifier
                                .size(26.dp)
                                .clip(CircleShape)
                                .background(noteColorToCompose(c))
                                .border(
                                    width = if (selected) 2.5.dp else 0.dp,
                                    color = if (selected) palette.textPrimary else Color.Transparent,
                                    shape = CircleShape,
                                )
                                .clickable {
                                    onPatchMetadata(
                                        if (selected) {
                                            emptyMetadataPatch(colorClear = true)
                                        } else {
                                            emptyMetadataPatch(color = c)
                                        },
                                    )
                                },
                        )
                    }
                }
            }

            // Tags editor
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Tags", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = tagInput,
                        onValueChange = { tagInput = it },
                        placeholder = { Text("Add #tag", color = palette.textMuted) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = palette.bgCanvas,
                            unfocusedContainerColor = palette.bgCanvas,
                            focusedTextColor = palette.textPrimary,
                            unfocusedTextColor = palette.textPrimary,
                        ),
                    )
                    TextButton(
                        onClick = {
                            if (tagInput.trim().isNotEmpty()) {
                                onPatchMetadata(emptyMetadataPatch(addTag = tagInput))
                                tagInput = ""
                            }
                        },
                    ) {
                        Text("Add", color = palette.accentPrimary)
                    }
                }
                if (metadata.tags.isNotEmpty()) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        metadata.tags.forEach { t ->
                            FilterChip(
                                selected = true,
                                onClick = { onPatchMetadata(emptyMetadataPatch(removeTag = t)) },
                                label = { Text("#$t") },
                                trailingIcon = {
                                    Icon(Icons.Rounded.Close, contentDescription = "Remove tag", modifier = Modifier.size(14.dp))
                                },
                            )
                        }
                    }
                }
            }

            // Weather & Location
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Weather & Location", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = weatherInput,
                        onValueChange = { weatherInput = it },
                        placeholder = { Text("Weather", color = palette.textMuted) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = locationInput,
                        onValueChange = { locationInput = it },
                        placeholder = { Text("Location", color = palette.textMuted) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(
                        onClick = {
                            val w = weatherInput.trim()
                            val l = locationInput.trim()
                            onPatchMetadata(
                                emptyMetadataPatch(
                                    weather = w.ifEmpty { null },
                                    weatherClear = w.isEmpty(),
                                    location = l.ifEmpty { null },
                                    locationClear = l.isEmpty(),
                                ),
                            )
                        },
                    ) {
                        Text("Set", color = palette.accentPrimary)
                    }
                }
            }

            // Reminder
            val context = LocalContext.current
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Reminder", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(
                            onClick = {
                                val tomorrow = LocalDate.now().plusDays(1).toString() + " 09:00"
                                reminderInput = tomorrow
                                onPatchMetadata(emptyMetadataPatch(reminder = tomorrow))
                            },
                        ) {
                            Text("Tomorrow 09:00", color = palette.accentPrimary)
                        }
                        if (metadata.reminder != null) {
                            TextButton(
                                onClick = {
                                    reminderInput = ""
                                    onPatchMetadata(emptyMetadataPatch(reminderClear = true))
                                },
                            ) {
                                Text("Clear", color = Color(0xFFEF4444))
                            }
                        }
                    }
                }
                Surface(
                    shape = FolioShapes.CardShape,
                    color = palette.bgCanvas,
                    border = BorderStroke(
                        1.dp,
                        if (reminderInput.isNotBlank()) palette.accentPrimary else palette.borderHairline,
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            val parts = parseReminderPickerParts(reminderInput)
                            android.app.DatePickerDialog(
                                context,
                                { _, y, mZero, d ->
                                    android.app.TimePickerDialog(
                                        context,
                                        { _, h, min ->
                                            val formatted = formatReminderPickerTimestamp(y, mZero + 1, d, h, min)
                                            reminderInput = formatted
                                            onPatchMetadata(emptyMetadataPatch(reminder = formatted))
                                        },
                                        parts.hour,
                                        parts.minute,
                                        true,
                                    ).show()
                                },
                                parts.year,
                                parts.month - 1,
                                parts.day,
                            ).show()
                        },
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.CalendarMonth,
                            contentDescription = "Pick reminder date and time",
                            tint = if (reminderInput.isNotBlank()) palette.accentPrimary else palette.textMuted,
                            modifier = Modifier.size(18.dp),
                        )
                        Text(
                            text = reminderInput.ifBlank { "Tap to pick date & time..." },
                            color = if (reminderInput.isNotBlank()) palette.textPrimary else palette.textMuted,
                            style = MaterialTheme.typography.bodyMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = if (reminderInput.isBlank()) "Pick" else "Change",
                            color = palette.accentPrimary,
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                }
            }

            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Favorite Categories", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    categoryNames.forEach { name ->
                        val selected = activeCategories.any { it.equals(name, ignoreCase = true) }
                        FilterChip(
                            selected = selected,
                            onClick = { onToggleFavoriteCategory(name) },
                            label = { Text(if (selected) "★ $name" else "☆ $name") },
                            colors = FilterChipDefaults.filterChipColors(
                                selectedContainerColor = palette.bgTabActive,
                                selectedLabelColor = palette.accentPrimary,
                                containerColor = palette.bgCanvas,
                                labelColor = palette.textSecondary,
                            ),
                        )
                    }
                }
            }

            HorizontalDivider(color = palette.borderHairline)

            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Export Note", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    FilterChip(
                        selected = false,
                        onClick = onExportMarkdown,
                        label = { Text(".md") },
                        modifier = Modifier.weight(1f),
                    )
                    FilterChip(
                        selected = false,
                        onClick = onExportHtml,
                        label = { Text(".html") },
                        modifier = Modifier.weight(1f),
                    )
                    FilterChip(
                        selected = true,
                        onClick = onExportZip,
                        label = { Text(".zip") },
                        modifier = Modifier.weight(1f),
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = palette.bgTabActive,
                            selectedLabelColor = palette.accentPrimary,
                        ),
                    )
                }
            }

            if (canMoveToTrash) {
                Surface(
                    onClick = onMoveToTrash,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = palette.bgCanvas,
                    border = BorderStroke(1.dp, Color(0x55EF4444)),
                ) {
                    Text(
                        text = "Move Note to Trash",
                        color = Color(0xFFEF4444),
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                    )
                }
            }

            HorizontalDivider(color = palette.borderHairline)

            // Backlinks & Outbound Links
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Backlinks (${relations.backlinks.size}) · Links (${relations.outbound.size})",
                    color = palette.textSecondary,
                    style = MaterialTheme.typography.labelMedium,
                )
                if (relations.backlinks.isEmpty() && relations.outbound.isEmpty()) {
                    Text(
                        text = "Use [[Note Title]] to connect notes together.",
                        color = palette.textMuted,
                        style = MaterialTheme.typography.labelSmall,
                    )
                } else {
                    relations.backlinks.forEach { hit ->
                        Surface(
                            onClick = { onOpenLinkedPath(hit.sourcePath) },
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(8.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        text = "← ${hit.sourceTitle}",
                                        color = palette.accentPrimary,
                                        style = MaterialTheme.typography.labelMedium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text("L${hit.lineNumber}", color = palette.textMuted, style = MaterialTheme.typography.labelSmall)
                                }
                                Text(
                                    text = hit.snippet,
                                    color = palette.textSecondary,
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                    relations.outbound.forEach { link ->
                        val label = link.alias ?: link.target
                        val targetPath = link.resolvedPath
                        Surface(
                            onClick = { if (targetPath != null) onOpenLinkedPath(targetPath) },
                            enabled = targetPath != null,
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(8.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Text(
                                text = if (targetPath != null) "→ $label" else "→ $label (missing)",
                                color = if (targetPath != null) palette.textPrimary else palette.textMuted,
                                style = MaterialTheme.typography.labelMedium,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                            )
                        }
                    }
                }
            }

            HorizontalDivider(color = palette.borderHairline)

            // Note History & DiffViewer
            val tsFormatter = DateTimeFormatter.ofPattern("MMM d, HH:mm:ss").withZone(ZoneId.systemDefault())
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Note History (${revisions.size})",
                    color = palette.textSecondary,
                    style = MaterialTheme.typography.labelMedium,
                )
                if (revisions.isEmpty()) {
                    Text(
                        text = "Save edits to build version snapshots.",
                        color = palette.textMuted,
                        style = MaterialTheme.typography.labelSmall,
                    )
                } else {
                    revisions.take(8).forEach { rev ->
                        val selected = selectedRevisionId == rev.revId
                        val tsLabel = runCatching {
                            tsFormatter.format(Instant.ofEpochSecond(rev.createdAtEpochSecs.toLong()))
                        }.getOrDefault(rev.revId)
                        Surface(
                            onClick = { onSelectRevision(rev.revId) },
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(8.dp),
                            color = if (selected) palette.bgTabActive else palette.bgCanvas,
                            border = BorderStroke(1.dp, if (selected) palette.accentPrimary else palette.borderHairline),
                        ) {
                            Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(tsLabel, color = palette.textPrimary, style = MaterialTheme.typography.labelMedium)
                                    Text("${rev.byteLen} B", color = palette.textMuted, style = MaterialTheme.typography.labelSmall)
                                }
                                Text(
                                    text = rev.summary,
                                    color = palette.textSecondary,
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }

                    if (selectedRevisionId != null) {
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(8.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text("Diff vs Current", color = palette.textPrimary, style = MaterialTheme.typography.labelMedium)
                                    TextButton(onClick = { onRestoreRevision(selectedRevisionId) }) {
                                        Text("Restore", color = palette.accentPrimary)
                                    }
                                }
                                if (diffHunks.isEmpty()) {
                                    Text("Snapshot matches current content.", color = palette.textMuted, style = MaterialTheme.typography.labelSmall)
                                } else {
                                    diffHunks.take(4).forEach { hunk ->
                                        hunk.lines.take(16).forEach { line ->
                                            val (prefix, bg, fg) = when (line.kind) {
                                                FolioDiffLineKind.ADDED -> Triple("+", Color(0x2222C55E), Color(0xFF22C55E))
                                                FolioDiffLineKind.REMOVED -> Triple("-", Color(0x22EF4444), Color(0xFFEF4444))
                                                FolioDiffLineKind.CONTEXT -> Triple(" ", Color.Transparent, palette.textSecondary)
                                            }
                                            Text(
                                                text = "$prefix ${line.text}",
                                                color = fg,
                                                fontFamily = FontFamily.Monospace,
                                                style = MaterialTheme.typography.labelSmall,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .background(bg, RoundedCornerShape(4.dp))
                                                    .padding(horizontal = 4.dp, vertical = 1.dp),
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun emptyMetadataPatch(
    pinned: Boolean? = null,
    archived: Boolean? = null,
    color: FolioNoteColor? = null,
    colorClear: Boolean = false,
    addTag: String? = null,
    removeTag: String? = null,
    weather: String? = null,
    weatherClear: Boolean = false,
    location: String? = null,
    locationClear: Boolean = false,
    reminder: String? = null,
    reminderClear: Boolean = false,
): FolioNoteMetadataPatch = FolioNoteMetadataPatch(
    mood = null,
    moodClear = false,
    pinned = pinned,
    archived = archived,
    locked = null,
    color = color,
    colorClear = colorClear,
    addTag = addTag,
    removeTag = removeTag,
    weather = weather,
    weatherClear = weatherClear,
    location = location,
    locationClear = locationClear,
    reminder = reminder,
    reminderClear = reminderClear,
)

data class ReminderPickerParts(
    val year: Int,
    val month: Int,
    val day: Int,
    val hour: Int,
    val minute: Int,
)

fun parseReminderPickerParts(
    raw: String?,
    fallbackNow: LocalDateTime = LocalDateTime.now(),
): ReminderPickerParts {
    val clean = raw.orEmpty().trim()
    if (clean.isNotEmpty()) {
        val formatter = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")
        val parsed = runCatching { LocalDateTime.parse(clean, formatter) }.getOrNull()
        if (parsed != null) {
            return ReminderPickerParts(
                year = parsed.year,
                month = parsed.monthValue,
                day = parsed.dayOfMonth,
                hour = parsed.hour,
                minute = parsed.minute,
            )
        }
    }
    return ReminderPickerParts(
        year = fallbackNow.year,
        month = fallbackNow.monthValue,
        day = fallbackNow.dayOfMonth,
        hour = 9,
        minute = 0,
    )
}

fun formatReminderPickerTimestamp(
    year: Int,
    month: Int,
    day: Int,
    hour: Int,
    minute: Int,
): String = "%04d-%02d-%02d %02d:%02d".format(
    year,
    month.coerceIn(1, 12),
    day.coerceIn(1, 31),
    hour.coerceIn(0, 23),
    minute.coerceIn(0, 59),
)
