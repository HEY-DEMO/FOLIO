package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudDone
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.folio.notes.ui.SyncModalUi
import app.folio.notes.update.UpdateUiStatus
import app.folio.notes.update.updateStatusIsBusy
import app.folio.notes.update.updateStatusText
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes
import app.folio.notes.ui.theme.parseHexColor
import uniffi.folio_ffi.FolioAppLockStatus
import uniffi.folio_ffi.FolioDailyReminderConfig

enum class SettingsCategory {
    APPEARANCE,
    REMINDERS,
    SECURITY,
    SYNC_BACKUP,
    UPDATES,
}

fun settingsCategoryLabel(category: SettingsCategory): String = when (category) {
    SettingsCategory.APPEARANCE -> "Appearance"
    SettingsCategory.REMINDERS -> "Journal & Reminders"
    SettingsCategory.SECURITY -> "Security"
    SettingsCategory.SYNC_BACKUP -> "Sync & Backup"
    SettingsCategory.UPDATES -> "Updates"
}

private fun settingsCategoryIcon(category: SettingsCategory): ImageVector = when (category) {
    SettingsCategory.APPEARANCE -> Icons.Rounded.Palette
    SettingsCategory.REMINDERS -> Icons.Rounded.CalendarMonth
    SettingsCategory.SECURITY -> Icons.Rounded.Lock
    SettingsCategory.SYNC_BACKUP -> Icons.Rounded.CloudDone
    SettingsCategory.UPDATES -> Icons.Rounded.Download
}

fun formatReminderTime(hour: Int, minute: Int): String {
    val h = ((hour % 24) + 24) % 24
    val m = ((minute % 60) + 60) % 60
    return "%02d:%02d".format(h, m)
}

private val SETTINGS_FONT_FAMILIES = listOf(
    "Monospace",
    "Sans Serif",
    "Serif",
    "Cursive",
    "Cascadia Mono",
    "Consolas",
    "Segoe UI",
    "Georgia",
    "Menlo",
    "Roboto",
)

private val SETTINGS_FONT_SIZES = listOf(12f, 14f, 15f, 16f, 18f, 20f, 24f, 28f, 32f)

private val SETTINGS_ACCENT_SWATCHES = listOf(
    "Default" to null,
    "Blue" to "#60a5fa",
    "Emerald" to "#34d399",
    "Amber" to "#fbbf24",
    "Pink" to "#f472b6",
    "Violet" to "#c084fc",
)

private val SETTINGS_TEXT_SWATCHES = listOf(
    "Default" to null,
    "Ink" to "#18181b",
    "Slate" to "#475569",
    "Light" to "#e4e4e7",
    "Blue" to "#60a5fa",
    "Teal" to "#2dd4bf",
    "Emerald" to "#34d399",
    "Amber" to "#fbbf24",
    "Rose" to "#fb7185",
)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SettingsModalSheet(
    palette: FolioPalette,
    activeCategory: SettingsCategory,
    darkMode: Boolean,
    defaultFontFamily: String,
    defaultFontSize: Float,
    defaultTextColor: String?,
    defaultAccentColor: String?,
    dailyReminder: FolioDailyReminderConfig,
    appLockStatus: FolioAppLockStatus,
    syncModal: SyncModalUi?,
    trashCount: Int,
    checkUpdatesOnStartup: Boolean,
    currentVersion: String,
    updateStatus: UpdateUiStatus,
    onSelectCategory: (SettingsCategory) -> Unit,
    onToggleTheme: () -> Unit,
    onSetDefaultFont: (String) -> Unit,
    onSetDefaultSize: (Float) -> Unit,
    onSetDefaultTextColor: (String?) -> Unit,
    onSetDefaultAccentColor: (String?) -> Unit,
    onToggleDailyReminder: () -> Unit,
    onStepReminderHour: (Int) -> Unit,
    onSetReminderMinute: (UByte) -> Unit,
    onSaveAppPin: (pin: String, idleMinutes: UInt, allowBio: Boolean) -> Unit,
    onUpdateAppLock: (enabled: Boolean, idleMinutes: UInt, allowBio: Boolean) -> Unit,
    onLockAppNow: () -> Unit,
    onClearAppPin: () -> Unit,
    onUpdateSync: ((SyncModalUi) -> SyncModalUi) -> Unit,
    onDiscoverRepos: () -> Unit,
    onSelectRepo: (String) -> Unit,
    onConnectPat: () -> Unit,
    onSyncNow: () -> Unit,
    onDisconnectSync: () -> Unit,
    onExportWorkspaceZip: () -> Unit,
    onEmptyTrash: () -> Unit,
    onCheckForUpdates: () -> Unit,
    onSetCheckUpdatesOnStartup: (Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        shape = FolioShapes.SheetShape,
        containerColor = palette.bgChrome,
        contentColor = palette.textPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Rounded.Settings, contentDescription = null, tint = palette.accentPrimary)
                    Text(
                        text = "Settings",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = palette.textPrimary,
                    )
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Rounded.Close, contentDescription = "Close Settings", tint = palette.textSecondary)
                }
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                SettingsCategory.entries.forEach { cat ->
                    val selected = activeCategory == cat
                    FilterChip(
                        selected = selected,
                        onClick = { onSelectCategory(cat) },
                        leadingIcon = {
                            Icon(
                                imageVector = settingsCategoryIcon(cat),
                                contentDescription = null,
                                modifier = Modifier.size(16.dp),
                            )
                        },
                        label = { Text(settingsCategoryLabel(cat)) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = palette.accentSoft,
                            selectedLabelColor = palette.accentPrimary,
                            selectedLeadingIconColor = palette.accentPrimary,
                            containerColor = palette.bgCanvas,
                            labelColor = palette.textSecondary,
                        ),
                    )
                }
            }

            HorizontalDivider(color = palette.borderHairline)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(420.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                when (activeCategory) {
                    SettingsCategory.APPEARANCE -> {
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Icon(
                                        imageVector = if (darkMode) Icons.Rounded.DarkMode else Icons.Rounded.LightMode,
                                        contentDescription = null,
                                        tint = palette.accentPrimary,
                                    )
                                    Column {
                                        Text("Theme Mode", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                                        Text(
                                            if (darkMode) "Obsidian Slate (Dark)" else "Warm Paper (Light)",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = palette.textMuted,
                                        )
                                    }
                                }
                                Switch(checked = darkMode, onCheckedChange = { onToggleTheme() })
                            }
                        }

                        Text("Accent Color", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        SettingsSwatchGrid(
                            palette = palette,
                            swatches = SETTINGS_ACCENT_SWATCHES,
                            activeHex = defaultAccentColor,
                            onPick = onSetDefaultAccentColor,
                        )

                        Text("Default Editor Font", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            SETTINGS_FONT_FAMILIES.forEach { family ->
                                val selected = defaultFontFamily.equals(family, ignoreCase = true)
                                FilterChip(
                                    selected = selected,
                                    onClick = { onSetDefaultFont(family) },
                                    label = { Text(family) },
                                    colors = FilterChipDefaults.filterChipColors(
                                        selectedContainerColor = palette.accentSoft,
                                        selectedLabelColor = palette.accentPrimary,
                                    ),
                                )
                            }
                        }

                        Text("Default Size (px)", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            SETTINGS_FONT_SIZES.forEach { sz ->
                                val selected = defaultFontSize.toInt() == sz.toInt()
                                FilterChip(
                                    selected = selected,
                                    onClick = { onSetDefaultSize(sz) },
                                    label = { Text("${sz.toInt()} px") },
                                    colors = FilterChipDefaults.filterChipColors(
                                        selectedContainerColor = palette.accentSoft,
                                        selectedLabelColor = palette.accentPrimary,
                                    ),
                                )
                            }
                        }

                        Text("Default Text Color", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        SettingsSwatchGrid(
                            palette = palette,
                            swatches = SETTINGS_TEXT_SWATCHES,
                            activeHex = defaultTextColor,
                            onPick = onSetDefaultTextColor,
                        )
                    }

                    SettingsCategory.REMINDERS -> {
                        Text(
                            text = "Receive a gentle local reminder when today's daily journal hasn't been opened after your target time.",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.textSecondary,
                        )
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text("Enable Daily Journal Reminder", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                                Switch(
                                    checked = dailyReminder.enabled,
                                    onCheckedChange = { onToggleDailyReminder() },
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Reminder Hour", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                OutlinedButton(onClick = { onStepReminderHour(-1) }) { Text("−") }
                                Text(
                                    text = formatReminderTime(dailyReminder.hour.toInt(), dailyReminder.minute.toInt()),
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.SemiBold,
                                    color = palette.textPrimary,
                                )
                                OutlinedButton(onClick = { onStepReminderHour(1) }) { Text("+") }
                            }
                        }

                        Text("Minute", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(0, 15, 30, 45).forEach { min ->
                                val selected = dailyReminder.minute.toInt() == min
                                FilterChip(
                                    selected = selected,
                                    onClick = { onSetReminderMinute(min.toUByte()) },
                                    label = { Text(":%02d".format(min)) },
                                    colors = FilterChipDefaults.filterChipColors(
                                        selectedContainerColor = palette.accentSoft,
                                        selectedLabelColor = palette.accentPrimary,
                                    ),
                                )
                            }
                        }
                    }

                    SettingsCategory.SECURITY -> {
                        AppLockSettingsBody(
                            palette = palette,
                            status = appLockStatus,
                            onSavePin = onSaveAppPin,
                            onUpdateSettings = onUpdateAppLock,
                            onLockNow = onLockAppNow,
                            onClearPin = onClearAppPin,
                        )
                    }

                    SettingsCategory.SYNC_BACKUP -> {
                        if (syncModal != null) {
                            SyncModalBody(
                                modal = syncModal,
                                palette = palette,
                                onUpdate = onUpdateSync,
                                onDiscoverRepos = onDiscoverRepos,
                                onSelectRepo = onSelectRepo,
                                onConnectPat = onConnectPat,
                                onSyncNow = onSyncNow,
                                onDisconnect = onDisconnectSync,
                            )
                        }

                        HorizontalDivider(color = palette.borderHairline)

                        Text("Workspace Backup & Trash", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        Surface(
                            onClick = onExportWorkspaceZip,
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Icon(Icons.Rounded.Download, contentDescription = null, tint = palette.accentPrimary)
                                Text("Export Workspace Backup (.zip)", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                            }
                        }

                        Surface(
                            onClick = { if (trashCount > 0) onEmptyTrash() },
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(
                                1.dp,
                                if (trashCount > 0) palette.statusError.copy(alpha = 0.5f) else palette.borderHairline,
                            ),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Icon(
                                    Icons.Rounded.DeleteOutline,
                                    contentDescription = null,
                                    tint = if (trashCount > 0) palette.statusError else palette.textMuted,
                                )
                                Text(
                                    text = "Empty Trash ($trashCount)",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = if (trashCount > 0) palette.statusError else palette.textMuted,
                                )
                            }
                        }
                    }

                    SettingsCategory.UPDATES -> {
                        val busy = updateStatusIsBusy(updateStatus)
                        Text("Application Updates", style = MaterialTheme.typography.labelMedium, color = palette.textSecondary)
                        Text(
                            text = "Current version: FOLIO v${currentVersion.ifBlank { "?" }}",
                            style = MaterialTheme.typography.bodySmall,
                            color = palette.textSecondary,
                        )
                        Text(
                            text = updateStatusText(updateStatus, currentVersion),
                            style = MaterialTheme.typography.bodySmall,
                            color = if (updateStatus is UpdateUiStatus.Error) palette.statusError else palette.textSecondary,
                        )
                        Surface(
                            onClick = { if (!busy) onCheckForUpdates() },
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Icon(
                                    Icons.Rounded.Download,
                                    contentDescription = null,
                                    tint = if (busy) palette.textMuted else palette.accentPrimary,
                                )
                                Text(
                                    text = if (busy) "Working..." else "Check for Updates",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = if (busy) palette.textMuted else palette.textPrimary,
                                )
                            }
                        }
                        Surface(
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp),
                            color = palette.bgCanvas,
                            border = BorderStroke(1.dp, palette.borderHairline),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text("Check for updates on startup", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                                Switch(
                                    checked = checkUpdatesOnStartup,
                                    onCheckedChange = onSetCheckUpdatesOnStartup,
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
private fun SettingsSwatchGrid(
    palette: FolioPalette,
    swatches: List<Pair<String, String?>>,
    activeHex: String?,
    onPick: (String?) -> Unit,
) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        swatches.forEach { (label, hex) ->
            val color = parseHexColor(hex) ?: palette.bgCard
            val active = activeHex == hex
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(color)
                    .border(
                        width = if (active) 2.5.dp else 1.dp,
                        color = if (active) palette.accentPrimary else palette.borderHairline,
                        shape = CircleShape,
                    )
                    .clickable { onPick(hex) },
                contentAlignment = Alignment.Center,
            ) {
                if (hex == null) {
                    Text("A", style = MaterialTheme.typography.labelMedium, color = palette.textPrimary)
                } else if (active) {
                    Icon(
                        imageVector = Icons.Rounded.Check,
                        contentDescription = label,
                        tint = Color.White,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }
    }
}
