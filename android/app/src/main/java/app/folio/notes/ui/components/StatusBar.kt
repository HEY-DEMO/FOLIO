package app.folio.notes.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CloudDone
import androidx.compose.material.icons.rounded.CloudOff
import androidx.compose.material.icons.rounded.CloudQueue
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioSyncStatus
import uniffi.folio_ffi.FolioTextStats

@Composable
fun StatusBar(
    palette: FolioPalette,
    pathLabel: String,
    isDirty: Boolean,
    lineEnding: String,
    stats: FolioTextStats,
    syncStatus: FolioSyncStatus,
    onClickSync: () -> Unit,
) {
    Surface(
        modifier = Modifier.fillMaxWidth(),
        color = palette.bgChrome,
        tonalElevation = 0.dp,
    ) {
        androidx.compose.foundation.layout.Column {
            HorizontalDivider(thickness = 1.dp, color = palette.borderHairline)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(32.dp)
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(
                        text = pathLabel,
                        style = MaterialTheme.typography.labelSmall,
                        color = palette.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (isDirty) {
                        Text(
                            text = "•",
                            style = MaterialTheme.typography.labelSmall,
                            color = palette.accentPrimary,
                        )
                    }
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "Ln ${stats.line}, Col ${stats.col}",
                        style = MaterialTheme.typography.labelSmall,
                        color = palette.textSecondary,
                    )
                    Text(
                        text = "${stats.words}w · $lineEnding",
                        style = MaterialTheme.typography.labelSmall,
                        color = palette.textMuted,
                    )
                    val (syncText, syncColor, syncIcon) = when (syncStatus) {
                        is FolioSyncStatus.NotConnected -> Triple("Local", palette.textMuted, Icons.Rounded.CloudOff)
                        is FolioSyncStatus.Syncing -> Triple("Syncing", palette.accentPrimary, Icons.Rounded.Sync)
                        is FolioSyncStatus.Synced -> Triple("Synced", palette.accentPrimary, Icons.Rounded.CloudDone)
                        is FolioSyncStatus.PendingLocal -> Triple("Pending", palette.accentPrimary, Icons.Rounded.CloudQueue)
                        is FolioSyncStatus.OfflinePending -> Triple("Offline", palette.textSecondary, Icons.Rounded.CloudOff)
                        is FolioSyncStatus.Conflict -> Triple("Conflict", palette.statusError, Icons.Rounded.WarningAmber)
                        is FolioSyncStatus.Error -> Triple("Error", palette.statusError, Icons.Rounded.WarningAmber)
                    }
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(6.dp))
                            .clickable(onClick = onClickSync)
                            .padding(horizontal = 4.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Icon(
                            imageVector = syncIcon,
                            contentDescription = syncText,
                            tint = syncColor,
                            modifier = Modifier.size(13.dp),
                        )
                        Text(
                            text = syncText,
                            style = MaterialTheme.typography.labelSmall,
                            color = syncColor,
                        )
                    }
                }
            }
        }
    }
}
