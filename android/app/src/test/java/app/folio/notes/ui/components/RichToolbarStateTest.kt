package app.folio.notes.ui.components

import app.folio.notes.rich.RichStyle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RichToolbarStateTest {
    @Test
    fun toolbarStatePreservesStickyActiveStyleAndClampsSliderRange() {
        assertEquals(
            listOf("FONT", "SIZE", "TEXT_COLOR", "HIGHLIGHT"),
            ToolbarMenu.entries.map { it.name },
        )

        val sticky = RichStyle(
            fontFamily = "Georgia",
            fontSize = 22f,
            bold = true,
            italic = true,
        )
        val display = formatBarDisplayState(
            activeStyle = sticky,
            defaultFontFamily = "monospace",
            defaultFontSize = 15f,
        )
        assertEquals("Georgia", display.activeFontLabel)
        assertEquals("22px", display.sizeLabel)
        assertEquals(22f, display.sizePx, 0.01f)
        assertTrue(display.isBold)
        assertTrue(display.isItalic)

        assertEquals(10f, clampPickerFontSize(4f), 0.01f)
        assertEquals(48f, clampPickerFontSize(72f), 0.01f)
        assertEquals(18f, clampPickerFontSize(18f), 0.01f)
    }

    @Test
    fun notePropertiesExposesLockActionForAnyUnlockedNoteOrJournal() {
        assertTrue(canShowNoteLockAction(isLockedOnDisk = false))
        assertFalse(canShowNoteLockAction(isLockedOnDisk = true))
    }
}
