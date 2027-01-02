package app.folio.notes.update

sealed class UpdateUiStatus {
    data object Idle : UpdateUiStatus()
    data object Checking : UpdateUiStatus()
    data object UpToDate : UpdateUiStatus()
    data class Downloading(val version: String) : UpdateUiStatus()
    data class ReadyToInstall(val version: String) : UpdateUiStatus()
    data class Error(val message: String) : UpdateUiStatus()
}

data class PendingUpdateInstall(
    val apkPath: String,
    val version: String,
    val requestId: Long = 0L,
)

fun updateStatusText(status: UpdateUiStatus, currentVersion: String): String = when (status) {
    UpdateUiStatus.Idle -> "FOLIO checks GitHub Releases for a newer version."
    UpdateUiStatus.Checking -> "Checking for updates..."
    UpdateUiStatus.UpToDate -> "FOLIO v${currentVersion.ifBlank { "?" }} is up to date."
    is UpdateUiStatus.Downloading -> "Downloading FOLIO v${status.version}..."
    is UpdateUiStatus.ReadyToInstall ->
        "FOLIO v${status.version} is ready. It opens the Android installer when FOLIO is unlocked and all notes are saved."
    is UpdateUiStatus.Error -> "Update failed: ${status.message}"
}

fun updateStatusIsBusy(status: UpdateUiStatus): Boolean =
    status is UpdateUiStatus.Checking || status is UpdateUiStatus.Downloading

fun canInstallUpdate(
    appLocked: Boolean,
    hasUnsavedEdits: Boolean,
    hasBlockingDialog: Boolean,
): Boolean = !appLocked && !hasUnsavedEdits && !hasBlockingDialog
