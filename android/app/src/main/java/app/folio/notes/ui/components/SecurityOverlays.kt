package app.folio.notes.ui.components

import android.content.Context
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Backspace
import androidx.compose.material.icons.rounded.Fingerprint
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.LockOpen
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.ui.theme.FolioPalette
import uniffi.folio_ffi.FolioAppLockStatus

fun launchSystemBiometricUnlock(
    context: Context,
    onAuthenticated: () -> Unit,
    onError: (String) -> Unit,
) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) {
        onError("Biometric prompt requires Android 9+")
        return
    }
    try {
        val signal = CancellationSignal()
        val prompt = BiometricPrompt.Builder(context)
            .setTitle("Unlock FOLIO Vault")
            .setSubtitle("Verify your identity to access notes")
            .setNegativeButton(
                "Use PIN",
                context.mainExecutor,
                { _, _ -> },
            )
            .build()
        prompt.authenticate(
            signal,
            context.mainExecutor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult?) {
                    onAuthenticated()
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) {
                    if (errorCode != BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED &&
                        errorCode != BiometricPrompt.BIOMETRIC_ERROR_CANCELED
                    ) {
                        onError(errString?.toString() ?: "Biometric authentication failed")
                    }
                }
            },
        )
    } catch (e: Throwable) {
        onError(e.message ?: "Biometrics unavailable")
    }
}

@Composable
fun AppLockOverlay(
    palette: FolioPalette,
    allowBiometric: Boolean,
    errorMessage: String?,
    onVerifyPin: (String) -> Unit,
    onBiometricUnlocked: () -> Unit,
) {
    var pin by remember { mutableStateOf("") }
    var bioError by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = palette.bgCanvas,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 32.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(
                imageVector = Icons.Rounded.Lock,
                contentDescription = null,
                tint = palette.accentPrimary,
                modifier = Modifier.size(44.dp),
            )
            Text(
                text = "FOLIO Vault Locked",
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.SemiBold,
                color = palette.textPrimary,
                modifier = Modifier.padding(top = 12.dp),
            )
            Text(
                text = "Enter your workspace PIN to view notes and journals.",
                style = MaterialTheme.typography.bodySmall,
                color = palette.textSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(top = 6.dp, bottom = 20.dp),
            )

            Surface(
                modifier = Modifier.fillMaxWidth(0.78f),
                shape = RoundedCornerShape(12.dp),
                color = palette.bgChrome,
                border = BorderStroke(1.dp, if ((errorMessage ?: bioError) != null) palette.statusError else palette.accentPrimary),
            ) {
                Text(
                    text = if (pin.isEmpty()) "Enter PIN" else "•".repeat(pin.length),
                    color = if (pin.isEmpty()) palette.textMuted else palette.textPrimary,
                    fontSize = 20.sp,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(vertical = 14.dp, horizontal = 16.dp),
                )
            }

            val err = errorMessage ?: bioError
            if (err != null) {
                Text(
                    text = err,
                    color = palette.statusError,
                    style = MaterialTheme.typography.labelMedium,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }

            Column(
                modifier = Modifier.padding(top = 20.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                val rows = listOf(
                    listOf("1", "2", "3"),
                    listOf("4", "5", "6"),
                    listOf("7", "8", "9"),
                )
                rows.forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { digit ->
                            KeypadButton(
                                label = digit,
                                palette = palette,
                                onClick = {
                                    if (pin.length < 16) {
                                        pin += digit
                                        bioError = null
                                    }
                                },
                            )
                        }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Surface(
                        onClick = { if (pin.isNotEmpty()) pin = pin.dropLast(1) },
                        modifier = Modifier.width(84.dp).height(52.dp),
                        shape = RoundedCornerShape(12.dp),
                        color = palette.bgChrome,
                        border = BorderStroke(1.dp, palette.borderHairline),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(Icons.AutoMirrored.Rounded.Backspace, contentDescription = "Backspace", tint = palette.textSecondary)
                        }
                    }
                    KeypadButton(
                        label = "0",
                        palette = palette,
                        onClick = { if (pin.length < 16) pin += "0" },
                    )
                    Surface(
                        onClick = {
                            val attempt = pin
                            pin = ""
                            onVerifyPin(attempt)
                        },
                        modifier = Modifier.width(84.dp).height(52.dp),
                        shape = RoundedCornerShape(12.dp),
                        color = palette.accentPrimary,
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Text(
                                text = "Unlock",
                                color = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            }

            if (allowBiometric && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                OutlinedButton(
                    onClick = {
                        launchSystemBiometricUnlock(
                            context = context,
                            onAuthenticated = onBiometricUnlocked,
                            onError = { bioError = it },
                        )
                    },
                    modifier = Modifier.padding(top = 18.dp),
                ) {
                    Icon(Icons.Rounded.Fingerprint, contentDescription = null, modifier = Modifier.size(18.dp))
                    Text("  Unlock with Biometrics")
                }
            }
        }
    }
}

@Composable
private fun KeypadButton(
    label: String,
    palette: FolioPalette,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        modifier = Modifier.width(84.dp).height(52.dp),
        shape = RoundedCornerShape(12.dp),
        color = palette.bgChrome,
        border = BorderStroke(1.dp, palette.borderHairline),
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(
                text = label,
                color = palette.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}

@Composable
fun AppLockSettingsDialog(
    palette: FolioPalette,
    status: FolioAppLockStatus,
    onSavePin: (pin: String, idleMinutes: UInt, allowBio: Boolean) -> Unit,
    onUpdateSettings: (enabled: Boolean, idleMinutes: UInt, allowBio: Boolean) -> Unit,
    onLockNow: () -> Unit,
    onClearPin: () -> Unit,
    onDismiss: () -> Unit,
) {
    var pinInput by remember { mutableStateOf("") }
    var idleMinutes by remember(status.idleLockMinutes) { mutableStateOf(status.idleLockMinutes) }
    var allowBio by remember(status.allowBiometric) { mutableStateOf(status.allowBiometric) }
    var localError by remember { mutableStateOf<String?>(null) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.bgChrome,
        title = { Text("App Lock Security", color = palette.textPrimary) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    text = "Protect FOLIO with a salted PIN and biometric prompt.",
                    color = palette.textSecondary,
                    style = MaterialTheme.typography.bodySmall,
                )
                if (status.hasPin) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Require PIN on Launch", color = palette.textPrimary, style = MaterialTheme.typography.bodyMedium)
                        Switch(
                            checked = status.enabled,
                            onCheckedChange = { onUpdateSettings(it, idleMinutes, allowBio) },
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Allow Biometric Unlock", color = palette.textPrimary, style = MaterialTheme.typography.bodyMedium)
                        Switch(
                            checked = allowBio,
                            onCheckedChange = {
                                allowBio = it
                                onUpdateSettings(status.enabled, idleMinutes, it)
                            },
                        )
                    }
                }
                Text("Idle Auto-Lock", color = palette.textSecondary, style = MaterialTheme.typography.labelMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(1u to "1m", 5u to "5m", 15u to "15m", 0u to "Off").forEach { (mins, lbl) ->
                        FilterChip(
                            selected = idleMinutes == mins,
                            onClick = {
                                idleMinutes = mins
                                if (status.hasPin) {
                                    onUpdateSettings(status.enabled, mins, allowBio)
                                }
                            },
                            label = { Text(lbl) },
                        )
                    }
                }
                OutlinedTextField(
                    value = pinInput,
                    onValueChange = {
                        pinInput = it
                        localError = null
                    },
                    label = { Text(if (status.hasPin) "Change PIN (4+ chars)" else "Set PIN (4+ chars)") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedBorderColor = palette.accentPrimary,
                        unfocusedBorderColor = palette.borderHairline,
                        focusedTextColor = palette.textPrimary,
                        unfocusedTextColor = palette.textPrimary,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                )
                if (localError != null) {
                    Text(localError!!, color = palette.statusError, style = MaterialTheme.typography.labelSmall)
                }
                if (status.hasPin) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        TextButton(onClick = onLockNow) {
                            Text("Lock Now", color = palette.accentPrimary)
                        }
                        TextButton(onClick = onClearPin) {
                            Text("Remove PIN", color = palette.statusError)
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    if (pinInput.length < 4) {
                        localError = "Enter at least 4 characters."
                    } else {
                        onSavePin(pinInput, idleMinutes, allowBio)
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = palette.accentPrimary),
            ) {
                Text("Save PIN", color = if (palette.isDark) Color(0xFF0A111F) else Color.White)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Close", color = palette.textSecondary)
            }
        },
    )
}

@Composable
fun NoteLockDialog(
    palette: FolioPalette,
    onEncrypt: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var pass by remember { mutableStateOf("") }
    var confirm by remember { mutableStateOf("") }
    var err by remember { mutableStateOf<String?>(null) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.bgChrome,
        title = { Text("Encrypt & Lock Note", color = palette.textPrimary) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    text = "Encrypts the note body with XChaCha20-Poly1305 before saving to disk and syncing to GitHub.",
                    color = palette.textSecondary,
                    style = MaterialTheme.typography.bodySmall,
                )
                OutlinedTextField(
                    value = pass,
                    onValueChange = {
                        pass = it
                        err = null
                    },
                    label = { Text("Passphrase (4+ chars)") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = confirm,
                    onValueChange = {
                        confirm = it
                        err = null
                    },
                    label = { Text("Confirm passphrase") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (err != null) {
                    Text(err!!, color = palette.statusError, style = MaterialTheme.typography.labelSmall)
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    when {
                        pass.length < 4 -> err = "Passphrase must be at least 4 characters."
                        pass != confirm -> err = "Passphrases do not match."
                        else -> onEncrypt(pass)
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = palette.accentPrimary),
            ) {
                Text("Encrypt", color = if (palette.isDark) Color(0xFF0A111F) else Color.White)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Cancel", color = palette.textSecondary)
            }
        },
    )
}

@Composable
fun LockedNoteUnlockCard(
    palette: FolioPalette,
    title: String,
    errorMessage: String?,
    onUnlockTemp: (String) -> Unit,
    onDecryptPermanent: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    var passphrase by remember(title) { mutableStateOf("") }
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(palette.bgCanvas)
            .padding(24.dp),
        contentAlignment = Alignment.Center,
    ) {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(16.dp),
            color = palette.bgChrome,
            border = BorderStroke(1.dp, palette.borderHairline),
        ) {
            Column(
                modifier = Modifier.padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Icon(
                    imageVector = Icons.Rounded.LockOpen,
                    contentDescription = null,
                    tint = palette.accentPrimary,
                    modifier = Modifier.size(36.dp),
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = palette.textPrimary,
                )
                Text(
                    text = "This note is encrypted with XChaCha20-Poly1305. Unlock temporarily or decrypt permanently.",
                    style = MaterialTheme.typography.bodySmall,
                    color = palette.textSecondary,
                    textAlign = TextAlign.Center,
                )
                OutlinedTextField(
                    value = passphrase,
                    onValueChange = { passphrase = it },
                    label = { Text("Note passphrase") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (errorMessage != null) {
                    Text(
                        text = errorMessage,
                        color = palette.statusError,
                        style = MaterialTheme.typography.labelSmall,
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        onClick = { onUnlockTemp(passphrase) },
                        modifier = Modifier.weight(1f),
                        colors = ButtonDefaults.buttonColors(containerColor = palette.accentPrimary),
                    ) {
                        Text(
                            text = "View Temp",
                            color = if (palette.isDark) Color(0xFF0A111F) else Color.White,
                        )
                    }
                    OutlinedButton(
                        onClick = { onDecryptPermanent(passphrase) },
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("Decrypt", color = palette.textPrimary)
                    }
                }
            }
        }
    }
}
