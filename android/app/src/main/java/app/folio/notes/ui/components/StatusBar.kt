package app.folio.notes.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .background(palette.bgChrome),
    ) {
        HorizontalDivider(
            modifier = Modifier.align(Alignment.TopCenter),
            thickness = 1.dp,
            color = palette.borderHairline,
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(26.dp)
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.weight(1f),
            ) {
                Text(
                    text = pathLabel,
                    color = palette.textSecondary,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (isDirty) {
                    Text(
                        text = "• unsaved",
                        color = palette.accentPrimary,
                        fontSize = 11.sp,
                    )
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = "Ln ${stats.line}, Col ${stats.col}",
                    color = palette.textSecondary,
                    fontSize = 11.sp,
                )
                Text(
                    text = "${stats.words}w · ${stats.chars}c",
                    color = palette.textSecondary,
                    fontSize = 11.sp,
                )
                Text(
                    text = "$lineEnding · UTF-8",
                    color = palette.textMuted,
                    fontSize = 11.sp,
                )
                val (syncText, syncColor) = when (syncStatus) {
                    is FolioSyncStatus.NotConnected -> "Local" to palette.textMuted
                    is FolioSyncStatus.Syncing -> "Syncing…" to palette.accentPrimary
                    is FolioSyncStatus.Synced -> "Synced" to palette.accentPrimary
                    is FolioSyncStatus.PendingLocal -> "Pending" to palette.accentPrimary
                    is FolioSyncStatus.OfflinePending -> "Offline" to palette.textSecondary
                    is FolioSyncStatus.Conflict -> "Conflict" to palette.statusError
                    is FolioSyncStatus.Error -> "Error" to palette.statusError
                }
                Text(
                    text = syncText,
                    color = syncColor,
                    fontSize = 11.sp,
                    modifier = Modifier.clickable(onClick = onClickSync),
                )
            }
        }
    }
}
