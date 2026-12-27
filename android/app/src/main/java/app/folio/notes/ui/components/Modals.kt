package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudDone
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import app.folio.notes.ui.PendingModalUi
import app.folio.notes.ui.SyncModalUi
import app.folio.notes.ui.theme.FolioPalette
import java.io.File

@Composable
fun ToastBanner(
    message: String,
    palette: FolioPalette,
    onDismiss: () -> Unit,
) {
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp),
        shape = RoundedCornerShape(12.dp),
        color = palette.bgTabActive,
        border = BorderStroke(1.dp, palette.accentPrimary.copy(alpha = 0.45f)),
        tonalElevation = 2.dp,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium,
                color = palette.textPrimary,
                modifier = Modifier.weight(1f),
            )
            IconButton(onClick = onDismiss, modifier = Modifier.size(28.dp)) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Dismiss",
                    tint = palette.textSecondary,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

@Composable
fun PendingConfirmDialog(
    modal: PendingModalUi,
    palette: FolioPalette,
    onConfirmPositive: () -> Unit,
    onConfirmNegative: () -> Unit,
    onDismiss: () -> Unit,
) {
    val (title, body, posLabel, negLabel) = when (modal) {
        is PendingModalUi.EmptyJournalPrompt -> listOf(
            "Empty Journal",
            "This journal has no content or mood selected. Keep an empty entry or discard it?",
            "Save Journal",
            "Discard",
        )
        is PendingModalUi.CloseDirtyTab -> listOf(
            "Save changes to \"${modal.title}\"?",
            "Your unsaved Markdown edits will be lost if you close without saving.",
            "Save",
            "Don't Save",
        )
        is PendingModalUi.OverwriteModified -> listOf(
            "File changed externally",
            "\"${modal.targetPath}\" changed on disk. Overwrite it with your current Note?",
            "Overwrite",
            "Cancel",
        )
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.bgChrome,
        titleContentColor = palette.textPrimary,
        textContentColor = palette.textSecondary,
        shape = RoundedCornerShape(20.dp),
        title = { Text(title, style = MaterialTheme.typography.titleMedium) },
        text = { Text(body, style = MaterialTheme.typography.bodyMedium) },
        confirmButton = {
            Button(
                onClick = onConfirmPositive,
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = palette.accentPrimary,
                    contentColor = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                ),
            ) {
                Text(posLabel, style = MaterialTheme.typography.labelLarge)
            }
        },
        dismissButton = {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                if (modal !is PendingModalUi.OverwriteModified) {
                    TextButton(onClick = onConfirmNegative) {
                        Text(negLabel, color = palette.statusError, style = MaterialTheme.typography.labelLarge)
                    }
                }
                TextButton(onClick = onDismiss) {
                    Text("Cancel", color = palette.textSecondary, style = MaterialTheme.typography.labelLarge)
                }
            }
        },
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SyncModalDialog(
    modal: SyncModalUi,
    palette: FolioPalette,
    onUpdate: ((SyncModalUi) -> SyncModalUi) -> Unit,
    onDiscoverRepos: () -> Unit,
    onSelectRepo: (String) -> Unit,
    onConnectPat: () -> Unit,
    onSyncNow: () -> Unit,
    onDisconnect: () -> Unit,
    onDismiss: () -> Unit,
) {
    var showPat by remember { mutableStateOf(false) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.bgChrome,
        titleContentColor = palette.textPrimary,
        textContentColor = palette.textSecondary,
        shape = RoundedCornerShape(20.dp),
        title = {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(
                    imageVector = if (modal.isConnected) Icons.Rounded.CloudDone else Icons.Rounded.Key,
                    contentDescription = null,
                    tint = palette.accentPrimary,
                )
                Text("GitHub Private Sync", style = MaterialTheme.typography.titleMedium)
            }
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val folderLabel = File(modal.syncFolderPath).name.ifEmpty { "sync_repo" }
                Text(
                    text = "Local folder: $folderLabel",
                    style = MaterialTheme.typography.labelMedium,
                    color = palette.textMuted,
                )

                if (modal.isConnected) {
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = palette.bgTabActive,
                        border = BorderStroke(1.dp, palette.borderHairline),
                    ) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(
                                text = "@${modal.username ?: "user"}",
                                style = MaterialTheme.typography.titleSmall,
                                color = palette.accentPrimary,
                            )
                            Text(
                                text = "Private repository: ${modal.repoName}",
                                style = MaterialTheme.typography.bodyMedium,
                                color = palette.textPrimary,
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            onClick = onSyncNow,
                            shape = RoundedCornerShape(10.dp),
                            modifier = Modifier.weight(1f),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.accentPrimary,
                                contentColor = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                            ),
                        ) {
                            Text("Sync Now", style = MaterialTheme.typography.labelLarge)
                        }
                        OutlinedButton(
                            onClick = onDisconnect,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, palette.statusError.copy(alpha = 0.6f)),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Disconnect", color = palette.statusError, style = MaterialTheme.typography.labelLarge)
                        }
                    }
                } else {
                    Text(
                        text = "Connect using a GitHub Personal Access Token. Existing private repos are reused automatically; new ones are created privately.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = palette.textSecondary,
                    )

                    OutlinedTextField(
                        value = modal.repoName,
                        onValueChange = { v -> onUpdate { it.copy(repoName = v) } },
                        label = { Text("Private Repo Name") },
                        singleLine = true,
                        shape = RoundedCornerShape(12.dp),
                        textStyle = MaterialTheme.typography.bodyMedium.copy(
                            color = palette.textPrimary,
                            fontFamily = FontFamily.Monospace,
                        ),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = palette.bgCanvas,
                            unfocusedContainerColor = palette.bgCanvas,
                            focusedBorderColor = palette.accentPrimary,
                            unfocusedBorderColor = palette.borderHairline,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )

                    OutlinedTextField(
                        value = modal.patInput,
                        onValueChange = { v -> onUpdate { it.copy(patInput = v) } },
                        label = { Text("Personal Access Token") },
                        placeholder = { Text("ghp_… or github_pat_…", color = palette.textMuted) },
                        singleLine = true,
                        shape = RoundedCornerShape(12.dp),
                        textStyle = MaterialTheme.typography.bodyMedium.copy(
                            color = palette.textPrimary,
                            fontFamily = FontFamily.Monospace,
                        ),
                        visualTransformation = if (showPat) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            IconButton(onClick = { showPat = !showPat }) {
                                Icon(
                                    imageVector = if (showPat) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility,
                                    contentDescription = if (showPat) "Hide token" else "Show token",
                                    tint = palette.textSecondary,
                                )
                            }
                        },
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = palette.bgCanvas,
                            unfocusedContainerColor = palette.bgCanvas,
                            focusedBorderColor = palette.accentPrimary,
                            unfocusedBorderColor = palette.borderHairline,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )

                    Text(
                        text = "Fine-grained PATs need Administration (R/W) + Contents (R/W) to create a repo, or Contents (R/W) for an existing private repo.",
                        style = MaterialTheme.typography.labelSmall,
                        color = palette.textMuted,
                    )

                    if (modal.accessibleRepos.isNotEmpty()) {
                        Text(
                            text = modal.discoveredOwner?.let { "Private repos for @$it:" } ?: "Detected private repos:",
                            style = MaterialTheme.typography.labelMedium,
                            color = palette.textSecondary,
                        )
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            modal.accessibleRepos.forEach { repo ->
                                val selected = repo.equals(modal.repoName.trim(), ignoreCase = true)
                                FilterChip(
                                    selected = selected,
                                    onClick = { onSelectRepo(repo) },
                                    label = { Text(repo, style = MaterialTheme.typography.labelMedium) },
                                    leadingIcon = if (selected) {
                                        { Icon(Icons.Rounded.Check, contentDescription = null, modifier = Modifier.size(16.dp)) }
                                    } else {
                                        null
                                    },
                                    colors = FilterChipDefaults.filterChipColors(
                                        containerColor = palette.bgCanvas,
                                        labelColor = palette.textPrimary,
                                        selectedContainerColor = palette.accentPrimary.copy(alpha = 0.16f),
                                        selectedLabelColor = palette.accentPrimary,
                                        selectedLeadingIconColor = palette.accentPrimary,
                                    ),
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedButton(
                            onClick = { if (!modal.busy) onDiscoverRepos() },
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, palette.borderHairline),
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 10.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(Icons.Rounded.Search, contentDescription = null, tint = palette.textPrimary, modifier = Modifier.size(16.dp))
                            Text(
                                text = if (modal.busy) " Checking" else " Find Repos",
                                style = MaterialTheme.typography.labelMedium,
                                color = palette.textPrimary,
                            )
                        }
                        Button(
                            onClick = { if (!modal.busy) onConnectPat() },
                            shape = RoundedCornerShape(10.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.accentPrimary,
                                contentColor = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                            ),
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(
                                text = if (modal.busy) "Connecting…" else "Connect",
                                style = MaterialTheme.typography.labelLarge,
                            )
                        }
                    }
                }

                modal.errorMessage?.let { err ->
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = palette.statusError.copy(alpha = 0.12f),
                        border = BorderStroke(1.dp, palette.statusError.copy(alpha = 0.4f)),
                    ) {
                        Text(
                            text = err,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.statusError,
                            modifier = Modifier.padding(10.dp),
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Close", color = palette.textSecondary, style = MaterialTheme.typography.labelLarge)
            }
        },
    )
}
