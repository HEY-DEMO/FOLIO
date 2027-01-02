package app.folio.notes.ui.navigation

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.material.icons.automirrored.rounded.Notes
import androidx.compose.material.icons.rounded.CalendarMonth
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Insights
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.folio.notes.ui.NoteTabUi
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes

enum class PrimaryDestination(
    val label: String,
    val icon: ImageVector,
) {
    JOURNALS("Journals", Icons.Rounded.CalendarMonth),
    NOTES("Notes", Icons.AutoMirrored.Rounded.Notes),
    MEMORIES("Memories", Icons.Rounded.PhotoLibrary),
    INSIGHTS("Insights", Icons.Rounded.Insights),
}

fun resolveDestination(
    journalsActive: Boolean,
    listViewOpen: Boolean,
    galleryOpen: Boolean,
    insightsOpen: Boolean,
): PrimaryDestination = when {
    insightsOpen -> PrimaryDestination.INSIGHTS
    galleryOpen -> PrimaryDestination.MEMORIES
    listViewOpen -> PrimaryDestination.NOTES
    journalsActive -> PrimaryDestination.JOURNALS
    else -> PrimaryDestination.JOURNALS
}

fun shouldShowBottomNav(
    isTabletRail: Boolean,
    imeVisible: Boolean,
    isLocked: Boolean,
): Boolean = !isTabletRail && !imeVisible && !isLocked

fun openTabBadgeLabel(tabCount: Int): String? =
    if (tabCount > 0) tabCount.toString() else null

@Composable
fun FolioBottomNavBar(
    palette: FolioPalette,
    currentDestination: PrimaryDestination,
    onSelectDestination: (PrimaryDestination) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        HorizontalDivider(thickness = 0.5.dp, color = palette.borderHairline)
        NavigationBar(
            containerColor = palette.bgChrome,
            contentColor = palette.textPrimary,
            tonalElevation = 0.dp,
        ) {
            PrimaryDestination.entries.forEach { dest ->
                val selected = currentDestination == dest
                NavigationBarItem(
                    selected = selected,
                    onClick = { onSelectDestination(dest) },
                    icon = {
                        Icon(
                            imageVector = dest.icon,
                            contentDescription = dest.label,
                            modifier = Modifier.size(22.dp),
                        )
                    },
                    label = {
                        Text(
                            text = dest.label,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                            maxLines = 1,
                        )
                    },
                    colors = NavigationBarItemDefaults.colors(
                        selectedIconColor = palette.accentPrimary,
                        selectedTextColor = palette.accentPrimary,
                        indicatorColor = palette.accentSoft,
                        unselectedIconColor = palette.textSecondary,
                        unselectedTextColor = palette.textSecondary,
                    ),
                )
            }
        }
    }
}

@Composable
fun FolioNavigationRail(
    palette: FolioPalette,
    currentDestination: PrimaryDestination,
    onSelectDestination: (PrimaryDestination) -> Unit,
) {
    NavigationRail(
        modifier = Modifier.fillMaxHeight(),
        containerColor = palette.bgChrome,
        contentColor = palette.textPrimary,
    ) {
        Spacer(modifier = Modifier.height(12.dp))
        PrimaryDestination.entries.forEach { dest ->
            val selected = currentDestination == dest
            NavigationRailItem(
                selected = selected,
                onClick = { onSelectDestination(dest) },
                icon = {
                    Icon(
                        imageVector = dest.icon,
                        contentDescription = dest.label,
                        modifier = Modifier.size(22.dp),
                    )
                },
                label = {
                    Text(
                        text = dest.label,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                    )
                },
                colors = NavigationRailItemDefaults.colors(
                    selectedIconColor = palette.accentPrimary,
                    selectedTextColor = palette.accentPrimary,
                    indicatorColor = palette.accentSoft,
                    unselectedIconColor = palette.textSecondary,
                    unselectedTextColor = palette.textSecondary,
                ),
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OpenTabsBottomSheet(
    palette: FolioPalette,
    tabs: List<NoteTabUi>,
    activeTabId: Long?,
    journalsActive: Boolean,
    onSelectJournals: () -> Unit,
    onSelectTab: (Long) -> Unit,
    onCloseTab: (Long) -> Unit,
    onNewNote: () -> Unit,
    onDismiss: () -> Unit,
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        shape = FolioShapes.SheetShape,
        containerColor = palette.bgElevated,
        contentColor = palette.textPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Open Documents (${tabs.size + 1})",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.textPrimary,
                )
                TextButton(
                    onClick = {
                        onDismiss()
                        onNewNote()
                    },
                ) {
                    Text("+ New Note", color = palette.accentPrimary)
                }
            }

            // Daily Journal shortcut row
            OpenTabSheetRow(
                palette = palette,
                title = "Daily Journal",
                subtitle = "Today & weekly journal stream",
                icon = Icons.Rounded.CalendarMonth,
                active = journalsActive,
                isDirty = false,
                onClick = {
                    onDismiss()
                    onSelectJournals()
                },
                onClose = null,
            )

            tabs.forEach { tab ->
                val isSelected = !journalsActive && tab.id == activeTabId
                OpenTabSheetRow(
                    palette = palette,
                    title = tab.title,
                    subtitle = "${tab.stats.words} words",
                    icon = Icons.Rounded.Description,
                    active = isSelected,
                    isDirty = tab.isDirty,
                    onClick = {
                        onDismiss()
                        onSelectTab(tab.id)
                    },
                    onClose = { onCloseTab(tab.id) },
                )
            }
        }
    }
}

@Composable
private fun OpenTabSheetRow(
    palette: FolioPalette,
    title: String,
    subtitle: String,
    icon: ImageVector,
    active: Boolean,
    isDirty: Boolean,
    onClick: () -> Unit,
    onClose: (() -> Unit)?,
) {
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .clip(FolioShapes.CardShape)
            .clickable(onClick = onClick),
        shape = FolioShapes.CardShape,
        color = if (active) palette.accentSoft else palette.bgCard,
        border = BorderStroke(
            width = 1.dp,
            color = if (active) palette.accentPrimary else palette.borderSubtle,
        ),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (active) palette.accentPrimary else palette.textSecondary,
                modifier = Modifier.size(20.dp),
            )
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleSmall,
                        color = palette.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (isDirty) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(palette.accentPrimary),
                        )
                    }
                }
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.textSecondary,
                )
            }
            if (onClose != null) {
                IconButton(onClick = onClose, modifier = Modifier.size(36.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = "Close tab",
                        tint = palette.textSecondary,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}
