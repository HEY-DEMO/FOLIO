package app.folio.notes.update

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdatePolicyTest {
    @Test
    fun statusTextsCoverIdleThroughErrorAndBusyState() {
        assertTrue(updateStatusText(UpdateUiStatus.Idle, "2.0.0").contains("GitHub Releases"))
        assertTrue(updateStatusText(UpdateUiStatus.Checking, "2.0.0").contains("Checking"))
        assertTrue(updateStatusText(UpdateUiStatus.UpToDate, "2.0.0").contains("v2.0.0"))
        assertTrue(updateStatusText(UpdateUiStatus.Downloading("2.3.0"), "2.0.0").contains("v2.3.0"))
        assertTrue(
            updateStatusText(UpdateUiStatus.ReadyToInstall("2.3.0"), "2.0.0").contains("installer"),
        )
        assertTrue(updateStatusText(UpdateUiStatus.Error("offline"), "2.0.0").contains("offline"))
        assertTrue(updateStatusIsBusy(UpdateUiStatus.Checking))
        assertTrue(updateStatusIsBusy(UpdateUiStatus.Downloading("2.3.0")))
        assertFalse(updateStatusIsBusy(UpdateUiStatus.UpToDate))
    }

    @Test
    fun installWaitsForUnlockSavedNotesAndClosedDialogs() {
        assertTrue(canInstallUpdate(appLocked = false, hasUnsavedEdits = false, hasBlockingDialog = false))
        assertFalse(canInstallUpdate(appLocked = true, hasUnsavedEdits = false, hasBlockingDialog = false))
        assertFalse(canInstallUpdate(appLocked = false, hasUnsavedEdits = true, hasBlockingDialog = false))
        assertFalse(canInstallUpdate(appLocked = false, hasUnsavedEdits = false, hasBlockingDialog = true))
    }
}
