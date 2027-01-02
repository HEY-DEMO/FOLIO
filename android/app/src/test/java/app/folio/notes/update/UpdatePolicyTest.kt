package app.folio.notes.update

import app.folio.notes.BuildConfig
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdatePolicyTest {
    @Test
    fun debugBuildIsolatesApplicationIdAndUsesSemverVersionCode() {
        assertEquals("app.folio.notes.debug", BuildConfig.APPLICATION_ID)
        assertTrue(
            "Expected -debug suffix on versionName, got ${BuildConfig.VERSION_NAME}",
            BuildConfig.VERSION_NAME.endsWith("-debug"),
        )
        val core = BuildConfig.VERSION_NAME.removeSuffix("-debug").split('.')
        assertEquals(3, core.size)
        val expectedCode = core[0].toInt() * 1_000_000 + core[1].toInt() * 1_000 + core[2].toInt()
        assertEquals(expectedCode, BuildConfig.VERSION_CODE)
    }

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
