package app.folio.notes.ui.components

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.ui.PendingModalUi
import app.folio.notes.ui.SyncModalUi
import app.folio.notes.ui.theme.FolioPalette

@Composable
fun ToastBanner(
    message: String,
    palette: FolioPalette,
    onDismiss: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(palette.bgTabActive)
            .border(1.dp, palette.statusError.copy(alpha = 0.6f))
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = message,
            color = palette.textPrimary,
            fontSize = 12.5.sp,
            modifier = Modifier.weight(1f),
        )
        Icon(
            imageVector = Icons.Outlined.Close,
            contentDescription = "Dismiss",
            tint = palette.textSecondary,
            modifier = Modifier.size(16.dp).clickable(onClick = onDismiss),
        )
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
        title = { Text(title, fontSize = 16.sp, fontWeight = FontWeight.SemiBold) },
        text = { Text(body, fontSize = 13.5.sp) },
        confirmButton = {
            TextButton(onClick = onConfirmPositive) {
                Text(posLabel, color = palette.accentPrimary, fontWeight = FontWeight.SemiBold)
            }
        },
        dismissButton = {
            Row {
                if (modal !is PendingModalUi.OverwriteModified) {
                    TextButton(onClick = onConfirmNegative) {
                        Text(negLabel, color = palette.statusError)
                    }
                }
                TextButton(onClick = onDismiss) {
                    Text("Cancel", color = palette.textSecondary)
                }
            }
        },
    )
}

@Composable
fun SyncModalDialog(
    modal: SyncModalUi,
    palette: FolioPalette,
    onUpdate: ((SyncModalUi) -> SyncModalUi) -> Unit,
    onStartDeviceLogin: () -> Unit,
    onConnectPat: () -> Unit,
    onSyncNow: () -> Unit,
    onDisconnect: () -> Unit,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.bgChrome,
        titleContentColor = palette.textPrimary,
        textContentColor = palette.textSecondary,
        title = {
            Text("GitHub Private Repo Sync", fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
        },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "SyncFolder: ${modal.syncFolderPath}",
                    color = palette.textMuted,
                    fontSize = 11.5.sp,
                )

                if (modal.isConnected) {
                    Text(
                        text = "Connected as @${modal.username ?: "user"} → ${modal.repoName}",
                        color = palette.accentPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        ModalActionButton("Sync Now", palette.accentPrimary, Color.White, onClick = onSyncNow)
                        ModalActionButton("Disconnect", palette.bgTabActive, palette.statusError, onClick = onDisconnect)
                    }
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        ModalTabChip("OAuth Device Flow", !modal.usePatTab, palette) {
                            onUpdate { it.copy(usePatTab = false, errorMessage = null) }
                        }
                        ModalTabChip("Fine-Grained PAT", modal.usePatTab, palette) {
                            onUpdate { it.copy(usePatTab = true, errorMessage = null) }
                        }
                    }

                    ModalTextField(
                        label = "Private Repo Name",
                        value = modal.repoName,
                        palette = palette,
                        onValueChange = { v -> onUpdate { it.copy(repoName = v) } },
                    )

                    if (modal.usePatTab) {
                        ModalTextField(
                            label = "GitHub Personal Access Token",
                            value = modal.patInput,
                            palette = palette,
                            secret = true,
                            onValueChange = { v -> onUpdate { it.copy(patInput = v) } },
                        )
                        ModalActionButton(
                            label = if (modal.busy) "Connecting…" else "Connect & Create Private Repo",
                            bg = palette.accentPrimary,
                            fg = Color.White,
                            onClick = { if (!modal.busy) onConnectPat() },
                        )
                    } else {
                        ModalTextField(
                            label = "OAuth Client ID",
                            value = modal.clientId,
                            palette = palette,
                            onValueChange = { v -> onUpdate { it.copy(clientId = v) } },
                        )
                        if (modal.userCode != null && modal.verificationUri != null) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(palette.bgCanvas)
                                    .border(1.dp, palette.accentPrimary, RoundedCornerShape(8.dp))
                                    .padding(10.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text("Enter code on GitHub:", color = palette.textSecondary, fontSize = 12.sp)
                                Text(
                                    text = modal.userCode,
                                    color = palette.accentPrimary,
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 18.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    ModalActionButton("Copy & Open GitHub", palette.accentPrimary, Color.White) {
                                        clipboard.setText(AnnotatedString(modal.userCode))
                                        runCatching {
                                            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(modal.verificationUri)))
                                        }
                                    }
                                }
                            }
                        } else {
                            ModalActionButton(
                                label = if (modal.busy) "Requesting code…" else "Start GitHub Login",
                                bg = palette.accentPrimary,
                                fg = Color.White,
                                onClick = { if (!modal.busy) onStartDeviceLogin() },
                            )
                        }
                    }
                }

                modal.errorMessage?.let { err ->
                    Text(text = err, color = palette.statusError, fontSize = 12.sp)
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Close", color = palette.textSecondary)
            }
        },
    )
}

@Composable
private fun ModalTabChip(label: String, active: Boolean, palette: FolioPalette, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (active) palette.bgTabActive else palette.bgCanvas)
            .border(1.dp, if (active) palette.accentPrimary else palette.borderHairline, RoundedCornerShape(6.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp),
    ) {
        Text(text = label, color = if (active) palette.textPrimary else palette.textSecondary, fontSize = 11.5.sp)
    }
}

@Composable
private fun ModalTextField(
    label: String,
    value: String,
    palette: FolioPalette,
    secret: Boolean = false,
    onValueChange: (String) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Text(text = label, color = palette.textSecondary, fontSize = 11.5.sp)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(6.dp))
                .background(palette.bgCanvas)
                .border(1.dp, palette.borderHairline, RoundedCornerShape(6.dp))
                .padding(horizontal = 10.dp, vertical = 8.dp),
        ) {
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = true,
                textStyle = TextStyle(color = palette.textPrimary, fontSize = 13.sp, fontFamily = FontFamily.Monospace),
                cursorBrush = SolidColor(palette.accentPrimary),
                visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun ModalActionButton(label: String, bg: Color, fg: Color, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(7.dp))
            .background(bg)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        Text(text = label, color = fg, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
    }
}
