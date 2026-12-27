package app.folio.notes.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.CalendarMonth
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.LightMode
import androidx.compose.material.icons.outlined.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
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
import androidx.compose.ui.unit.sp
import app.folio.notes.R
import app.folio.notes.ui.NoteTabUi
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioSyncStatus

@Composable
fun SidebarToggleGlyph(color: Color, modifier: Modifier = Modifier) {
    Canvas(modifier = modifier.size(16.dp, 13.dp)) {
        val stroke = 1.4.dp.toPx()
        drawRoundRect(
            color = color,
            topLeft = Offset(0.5f, 0.5f),
            size = Size(size.width - 1f, size.height - 1f),
            cornerRadius = CornerRadius(2.5.dp.toPx()),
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

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .background(palette.bgChrome),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(44.dp)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(30.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onToggleSidebar),
                contentAlignment = Alignment.Center,
            ) {
                SidebarToggleGlyph(color = palette.textSecondary)
            }

            Image(
                painter = painterResource(id = R.drawable.folio_logo),
                contentDescription = "FOLIO",
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .size(24.dp)
                    .clip(RoundedCornerShape(5.dp)),
            )

            Row(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .horizontalScroll(rememberScrollState()),
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                // Pinned Journals pill
                Box(
                    modifier = Modifier
                        .height(34.dp)
                        .clip(RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp))
                        .background(if (journalsActive) palette.bgTabActive else palette.bgChrome)
                        .clickable(onClick = onOpenJournals)
                        .padding(horizontal = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    if (journalsActive) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.TopCenter)
                                .fillMaxWidth()
                                .height(2.dp)
                                .background(palette.accentPrimary),
                        )
                    }
                    Icon(
                        imageVector = Icons.Outlined.CalendarMonth,
                        contentDescription = "Journals",
                        tint = if (journalsActive) palette.accentPrimary else palette.textSecondary,
                        modifier = Modifier.size(16.dp),
                    )
                }

                // Open Note Tabs
                tabs.forEach { tab ->
                    val isActive = !journalsActive && tab.id == activeTabId
                    Box(
                        modifier = Modifier
                            .height(34.dp)
                            .widthIn(max = 172.dp)
                            .clip(RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp))
                            .background(if (isActive) palette.bgTabActive else palette.bgChrome)
                            .clickable { onSelectTab(tab.id) },
                    ) {
                        if (isActive) {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopCenter)
                                    .fillMaxWidth()
                                    .height(2.dp)
                                    .background(palette.accentPrimary),
                            )
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxHeight()
                                .padding(horizontal = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = tab.title,
                                fontSize = 12.5.sp,
                                fontWeight = if (isActive) FontWeight.Medium else FontWeight.Normal,
                                color = if (isActive) palette.textPrimary else palette.textSecondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.widthIn(max = 112.dp),
                            )
                            if (tab.isDirty) {
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .background(palette.accentPrimary),
                                )
                            }
                            Icon(
                                imageVector = Icons.Outlined.Close,
                                contentDescription = "Close tab",
                                tint = palette.textMuted,
                                modifier = Modifier
                                    .size(14.dp)
                                    .clickable { onCloseTab(tab.id) },
                            )
                        }
                    }
                }

                Box(
                    modifier = Modifier
                        .align(Alignment.CenterVertically)
                        .size(28.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(onClick = onNewNote),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Add,
                        contentDescription = "New note",
                        tint = palette.textSecondary,
                        modifier = Modifier.size(17.dp),
                    )
                }
            }

            TopBarSyncPill(palette = palette, syncStatus = syncStatus, onClick = onOpenSyncModal)

            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onToggleTheme),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (palette.isDark) Icons.Outlined.LightMode else Icons.Outlined.DarkMode,
                    contentDescription = "Toggle theme",
                    tint = palette.textSecondary,
                    modifier = Modifier.size(16.dp),
                )
            }

            Box {
                Box(
                    modifier = Modifier
                        .size(28.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable { menuExpanded = true },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.MoreVert,
                        contentDescription = "More actions",
                        tint = palette.textSecondary,
                        modifier = Modifier.size(17.dp),
                    )
                }

                DropdownMenu(
                    expanded = menuExpanded,
                    onDismissRequest = { menuExpanded = false },
                    modifier = Modifier.background(palette.bgChrome),
                ) {
                    if (!journalsActive && activeTabId != null) {
                        DropdownMenuItem(
                            text = { Text("Save Note", color = palette.textPrimary, fontSize = 13.sp) },
                            onClick = {
                                menuExpanded = false
                                onSaveActive()
                            },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text("Open .md File…", color = palette.textPrimary, fontSize = 13.sp) },
                        onClick = {
                            menuExpanded = false
                            onOpenExternalSaf()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Export / Save As .md…", color = palette.textPrimary, fontSize = 13.sp) },
                        onClick = {
                            menuExpanded = false
                            onExportSaf()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text("Sync Now", color = palette.textPrimary, fontSize = 13.sp) },
                        onClick = {
                            menuExpanded = false
                            onSyncNow()
                        },
                    )
                }
            }
        }
        HorizontalDivider(
            modifier = Modifier.align(Alignment.BottomCenter),
            thickness = 1.dp,
            color = palette.borderHairline,
        )
    }
}

@Composable
private fun TopBarSyncPill(
    palette: FolioPalette,
    syncStatus: FolioSyncStatus,
    onClick: () -> Unit,
) {
    val (label, color) = when (syncStatus) {
        is FolioSyncStatus.NotConnected -> "Login" to palette.accentPrimary
        is FolioSyncStatus.Syncing -> "Syncing…" to palette.accentPrimary
        is FolioSyncStatus.Synced -> "Sync" to palette.textPrimary
        is FolioSyncStatus.PendingLocal -> "Sync •" to palette.accentPrimary
        is FolioSyncStatus.OfflinePending -> "Offline" to palette.textSecondary
        is FolioSyncStatus.Conflict -> "Conflict (${syncStatus.count})" to palette.statusError
        is FolioSyncStatus.Error -> "Error" to palette.statusError
    }
    Box(
        modifier = Modifier
            .height(26.dp)
            .clip(RoundedCornerShape(5.dp))
            .background(palette.bgTabActive)
            .border(1.dp, palette.borderHairline, RoundedCornerShape(5.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text = label, color = color, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
    }
}
