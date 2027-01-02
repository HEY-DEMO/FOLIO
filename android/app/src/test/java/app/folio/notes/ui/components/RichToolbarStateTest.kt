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
    fun colorWheelMathRoundtripsHexAndClampsWheelPoints() {
        assertEquals("#ff0000", hsvToHex(HsvColor(0f, 1f, 1f)))
        assertEquals("#00ff00", hsvToHex(HsvColor(120f, 1f, 1f)))
        assertEquals("#0000ff", hsvToHex(HsvColor(240f, 1f, 1f)))
        assertEquals("#ffffff", hsvToHex(HsvColor(180f, 0f, 1f)))

        val parsed = hexToHsv("#3b82f6")!!
        assertEquals("#3b82f6", hsvToHex(parsed))

        val (hRim, sRim) = wheelOffsetToHueSat(0f, 200f, 80f)
        assertEquals(90f, hRim, 0.01f)
        assertEquals(1f, sRim, 0.001f)

        val (h, s) = wheelOffsetToHueSat(-30f, 40f, 80f)
        val (dx, dy) = hueSatToWheelOffset(h, s, 80f)
        assertEquals(-30f, dx, 0.01f)
        assertEquals(40f, dy, 0.01f)
    }

    @Test
    fun reminderPickerHelpersParseExistingAndFormatZeroPaddedTimestamps() {
        val fallback = java.time.LocalDateTime.of(2027, 1, 2, 16, 40)
        assertEquals(ReminderPickerParts(2027, 1, 2, 9, 0), parseReminderPickerParts("", fallback))
        assertEquals(
            ReminderPickerParts(2027, 5, 19, 14, 5),
            parseReminderPickerParts("2027-05-19 14:05", fallback),
        )
        assertEquals(
            "2027-02-09 07:05",
            formatReminderPickerTimestamp(2027, 2, 9, 7, 5),
        )
    }

    @Test
    fun memoryGalleryHelpersResolveParentLabelAndMimeType() {
        val journalItem = uniffi.folio_ffi.FolioMemoryGalleryItem(
            imagePath = "/tmp/photo.jpg",
            markdownSrc = "assets/photo.jpg",
            alt = "Memory",
            parentPath = "/tmp/journals/2027-01-01.md",
            parentRelPath = "journals/2027-01-01.md",
            parentTitle = "Jan 1",
            isJournal = true,
            journalDate = "2027-01-01",
            modifiedMs = 100uL,
        )
        assertEquals("Open Journal", galleryParentActionLabel(journalItem))
        assertEquals("image/jpeg", galleryShareMimeType(journalItem.imagePath))
        assertEquals(
            "Open Note",
            galleryParentActionLabel(journalItem.copy(isJournal = false, journalDate = null)),
        )
        assertEquals("image/png", galleryShareMimeType("shot.PNG"))
    }
}
