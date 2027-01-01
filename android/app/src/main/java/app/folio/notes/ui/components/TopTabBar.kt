package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudDone
import androidx.compose.material.icons.rounded.CloudOff
import androidx.compose.material.icons.rounded.CloudQueue
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.FileOpen
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.IosShare
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.Menu
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.ViewAgenda
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.folio.notes.R
import app.folio.notes.ui.NoteTabUi
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioSyncStatus

@Composable
fun SidebarToggleGlyph(color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier = modifier.size(18.dp, 14.dp)) {
        val stroke = 1.5.dp.toPx()
        drawRoundRect(
            color = color,
            topLeft = Offset(0.5f, 0.5f),
            size = Size(size.width - 1f, size.height - 1f),
            cornerRadius = CornerRadius(3.dp.toPx()),
            style = Stroke(width = stroke),
        )
        val dividerX = size.width * 0.34f
        drawLine(
            color = color,
            start = Offset(dividerX, 1f),
            end = Offset(dividerX, size.height - 1f),
            strokeWidth = stroke,
        )
    }
}

@Composable
fun TopTabBar(
    palette: FolioPalette,
    tabs: List<NoteTabUi>,
    activeTabId: Long?,
    journalsActive: Boolean,
    syncStatus: FolioSyncStatus,
    onToggleSidebar: () -> Unit,
    onToggleListView: () -> Unit,
    onOpenProperties: () -> Unit,
    onOpenJournals: () -> Unit,
    onSelectTab: (Long) -> Unit,
    onCloseTab: (Long) -> Unit,
    onNewNote: () -> Unit,
    onOpenSyncModal: () -> Unit,
    onToggleTheme: () -> Unit,
    onOpenExternalSaf: () -> Unit,
    onSaveActive: () -> Unit,
    onExportSaf: () -> Unit,
    onSyncNow: () -> Unit,
) {
    var menuExpanded by remember { mutableStateOf(false) }

    Surface(
        modifier = Modifier.fillMaxWidth(),
        color = palette.bgChrome,
        tonalElevation = 0.dp,
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            // Material 3 App Bar (56dp height, accessible 48dp touch targets)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onToggleSidebar) {
                    Icon(
                        imageVector = Icons.Rounded.Menu,
                        contentDescription = "Open navigation drawer",
                        tint = palette.textPrimary,
                    )
                }

                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .clickable(onClick = onOpenJournals)
                        .padding(horizontal = 6.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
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
                        text = if (journalsActive || tabs.isEmpty()) "Journals" else "FOLIO",
                        style = MaterialTheme.typography.titleMedium,
                        color = palette.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                Spacer(modifier = Modifier.weight(1f))

                TopBarSyncPill(
                    palette = palette,
                    syncStatus = syncStatus,
                    onClick = onOpenSyncModal,
                )

                IconButton(onClick = onToggleListView) {
                    Icon(
                        imageVector = Icons.Rounded.ViewAgenda,
                        contentDescription = "Notes & Calendar List",
                        tint = palette.textSecondary,
                    )
                }

                IconButton(onClick = onNewNote) {
                    Icon(
                        imageVector = Icons.Rounded.Add,
                        contentDescription = "New note",
                        tint = palette.textPrimary,
                    )
                }

                IconButton(onClick = onToggleTheme) {
                    Icon(
                        imageVector = if (palette.isDark) Icons.Rounded.LightMode else Icons.Rounded.DarkMode,
                        contentDescription = "Toggle theme",
                        tint = palette.textSecondary,
                    )
                }

                Box {
                    IconButton(onClick = { menuExpanded = true }) {
                        Icon(
                            imageVector = Icons.Rounded.MoreVert,
                            contentDescription = "More actions",
                            tint = palette.textSecondary,
                        )
                    }

                    DropdownMenu(
                        expanded = menuExpanded,
                        onDismissRequest = { menuExpanded = false },
                        containerColor = palette.bgTabActive,
                    ) {
                        if (!journalsActive && activeTabId != null) {
                            DropdownMenuItem(
                                leadingIcon = {
                                    Icon(Icons.Rounded.Save, contentDescription = null, tint = palette.accentPrimary)
                                },
                                text = {
                                    Text("Save Note", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                                },
                                onClick = {
                                    menuExpanded = false
                                    onSaveActive()
                                },
                            )
                        }
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(Icons.Rounded.FileOpen, contentDescription = null, tint = palette.textSecondary)
                            },
                            text = {
                                Text("Open .md File…", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                            },
                            onClick = {
                                menuExpanded = false
                                onOpenExternalSaf()
                            },
                        )
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(Icons.Rounded.IosShare, contentDescription = null, tint = palette.textSecondary)
                            },
                            text = {
                                Text("Export / Save As .md…", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                            },
                            onClick = {
                                menuExpanded = false
                                onExportSaf()
                            },
                        )
                        HorizontalDivider(color = palette.borderHairline)
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(Icons.Rounded.Info, contentDescription = null, tint = palette.textSecondary)
                            },
                            text = {
                                Text("Note Properties", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                            },
                            onClick = {
                                menuExpanded = false
                                onOpenProperties()
                            },
                        )
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(Icons.Rounded.Sync, contentDescription = null, tint = palette.accentPrimary)
                            },
                            text = {
                                Text("Sync Now", style = MaterialTheme.typography.bodyMedium, color = palette.textPrimary)
                            },
                            onClick = {
                                menuExpanded = false
                                onSyncNow()
                            },
                        )
                    }
                }
            }

            // Secondary scrollable tab strip appears whenever Note tabs are open
            if (tabs.isNotEmpty()) {
                HorizontalDivider(thickness = 0.5.dp, color = palette.borderHairline)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    TabPill(
                        label = "Journals",
                        leadingIcon = Icons.Rounded.CalendarMonth,
                        active = journalsActive,
                        isDirty = false,
                        palette = palette,
                        onClick = onOpenJournals,
                        onClose = null,
                    )
                    tabs.forEach { tab ->
                        TabPill(
                            label = tab.title,
                            leadingIcon = Icons.Rounded.Description,
                            active = !journalsActive && tab.id == activeTabId,
                            isDirty = tab.isDirty,
                            palette = palette,
                            onClick = { onSelectTab(tab.id) },
                            onClose = { onCloseTab(tab.id) },
                        )
                    }
                }
            }

            HorizontalDivider(thickness = 1.dp, color = palette.borderHairline)
        }
    }
}

@Composable
private fun TabPill(
    label: String,
    leadingIcon: androidx.compose.ui.graphics.vector.ImageVector,
    active: Boolean,
    isDirty: Boolean,
    palette: FolioPalette,
    onClick: () -> Unit,
    onClose: (() -> Unit)?,
) {
    Surface(
        modifier = Modifier
            .height(34.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick),
        shape = RoundedCornerShape(10.dp),
        color = if (active) palette.accentPrimary.copy(alpha = 0.14f) else palette.bgTabActive,
        border = BorderStroke(
            width = 1.dp,
            color = if (active) palette.accentPrimary else palette.borderHairline,
        ),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = if (active) palette.accentPrimary else palette.textSecondary,
                modifier = Modifier.size(15.dp),
            )
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                color = if (active) palette.accentPrimary else palette.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 140.dp),
            )
            if (isDirty) {
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(palette.accentPrimary),
                )
            }
            if (onClose != null) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Close tab",
                    tint = palette.textSecondary,
                    modifier = Modifier
                        .size(16.dp)
                        .clip(CircleShape)
                        .clickable(onClick = onClose),
                )
            }
        }
    }
}

@Composable
private fun TopBarSyncPill(
    palette: FolioPalette,
    syncStatus: FolioSyncStatus,
    onClick: () -> Unit,
) {
    val (label, color, icon) = when (syncStatus) {
        is FolioSyncStatus.NotConnected -> Triple("Login", palette.accentPrimary, Icons.Rounded.CloudOff)
        is FolioSyncStatus.Syncing -> Triple("Syncing", palette.accentPrimary, Icons.Rounded.Sync)
        is FolioSyncStatus.Synced -> Triple("Synced", palette.accentPrimary, Icons.Rounded.CloudDone)
        is FolioSyncStatus.PendingLocal -> Triple("Pending", palette.accentPrimary, Icons.Rounded.CloudQueue)
        is FolioSyncStatus.OfflinePending -> Triple("Offline", palette.textSecondary, Icons.Rounded.CloudOff)
        is FolioSyncStatus.Conflict -> Triple("Conflict", palette.statusError, Icons.Rounded.WarningAmber)
        is FolioSyncStatus.Error -> Triple("Error", palette.statusError, Icons.Rounded.WarningAmber)
    }

    Surface(
        modifier = Modifier
            .padding(end = 4.dp)
            .clip(RoundedCornerShape(50))
            .clickable(onClick = onClick),
        shape = RoundedCornerShape(50),
        color = palette.bgTabActive,
        border = BorderStroke(1.dp, palette.borderHairline),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = color,
                modifier = Modifier.size(15.dp),
            )
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = color,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}
