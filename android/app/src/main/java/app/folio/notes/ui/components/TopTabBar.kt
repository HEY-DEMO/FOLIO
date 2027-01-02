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
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FileOpen
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.IosShare
import androidx.compose.material.icons.rounded.Menu
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Settings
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
import app.folio.notes.ui.navigation.openTabBadgeLabel
import app.folio.notes.ui.theme.FolioPalette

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
    destinationTitle: String,
    subtitle: String,
    tabs: List<NoteTabUi>,
    activeTabId: Long?,
    journalsActive: Boolean,
    onToggleSidebar: () -> Unit,
    onOpenTabsSheet: () -> Unit,
    onOpenProperties: () -> Unit,
    onOpenJournals: () -> Unit,
    onNewNote: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenExternalSaf: () -> Unit,
    onSaveActive: () -> Unit,
    onExportSaf: () -> Unit,
) {
    var menuExpanded by remember { mutableStateOf(false) }
    val tabsBadge = openTabBadgeLabel(tabs.size)

    Surface(
        modifier = Modifier.fillMaxWidth(),
        color = palette.bgChrome,
        tonalElevation = 0.dp,
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            // Material 3 Expressive Top App Bar (56dp+ touch targets, zero phone top tab strip)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(60.dp)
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
                        .weight(1f)
                        .clip(RoundedCornerShape(10.dp))
                        .clickable(onClick = onOpenJournals)
                        .padding(horizontal = 4.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Image(
                        painter = painterResource(id = R.drawable.folio_logo),
                        contentDescription = "FOLIO",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier
                            .size(28.dp)
                            .clip(RoundedCornerShape(8.dp)),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = destinationTitle,
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (subtitle.isNotBlank()) {
                            Text(
                                text = subtitle,
                                style = MaterialTheme.typography.labelSmall,
                                color = palette.textMuted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                if (tabsBadge != null) {
                    Surface(
                        onClick = onOpenTabsSheet,
                        modifier = Modifier.padding(horizontal = 2.dp),
                        shape = RoundedCornerShape(10.dp),
                        color = palette.accentSoft,
                        border = BorderStroke(1.dp, palette.accentPrimary.copy(alpha = 0.5f)),
                    ) {
                        Text(
                            text = tabsBadge,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.Bold,
                            color = palette.accentPrimary,
                            modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp),
                        )
                    }
                }

                IconButton(onClick = onOpenProperties) {
                    Icon(
                        imageVector = Icons.Rounded.Info,
                        contentDescription = "Properties",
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

                IconButton(onClick = onOpenSettings) {
                    Icon(
                        imageVector = Icons.Rounded.Settings,
                        contentDescription = "Settings",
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
                        containerColor = palette.bgElevated,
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
                    }
                }
            }

            HorizontalDivider(thickness = 0.5.dp, color = palette.borderHairline)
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
