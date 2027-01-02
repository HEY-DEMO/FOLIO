package app.folio.notes.rich

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ActiveTypingStyleTest {
    @Test
    fun patchesToggleStylesAndClearSingleFields() {
        val active = ActiveTypingStyle()
        active.applyPatch(StylePatch(color = "#ef4444", fontSize = 20f))
        active.applyPatch(StylePatch(bold = true))
        active.applyPatch(StylePatch(italic = true, underline = true))

        assertEquals("#ef4444", active.style.color)
        assertEquals(20f, active.style.fontSize)
        assertTrue(active.style.bold && active.style.italic && active.style.underline)
        assertFalse(active.style.isEmpty)

        // Turning Bold off keeps the other attributes.
        active.applyPatch(StylePatch(bold = false))
        assertFalse(active.style.bold)
        assertTrue(active.style.italic && active.style.underline)
        assertEquals("#ef4444", active.style.color)

        active.applyPatch(StylePatch(fontFamily = "Georgia", backgroundColor = "#fef08a"))
        assertEquals("Georgia", active.style.fontFamily)
        assertEquals("#fef08a", active.style.backgroundColor)

        active.applyPatch(StylePatch(clearFontFamily = true, clearBackgroundColor = true))
        assertNull(active.style.fontFamily)
        assertNull(active.style.backgroundColor)

        active.clear()
        assertEquals(RichStyle(), active.style)
        assertTrue(active.style.isEmpty)
    }

    @Test
    fun syncingFromCursorReplacesStyleAndKeepsTypingPatches() {
        val active = ActiveTypingStyle(RichStyle(bold = true, color = "#60a5fa"))
        assertTrue(active.style.bold)

        active.syncFrom(RichStyle(italic = true, backgroundColor = "#fef08a"))
        assertFalse(active.style.bold)
        assertTrue(active.style.italic)
        assertEquals("#fef08a", active.style.backgroundColor)

        active.applyPatch(StylePatch(underline = true))
        assertTrue(active.style.italic && active.style.underline)
        assertEquals("#fef08a", active.style.backgroundColor)
    }

    @Test
    fun mergeClearsFieldsAndTrimsSerials() {
        val base = RichStyle(fontFamily = "Georgia", fontSize = 18f, bold = true, color = "#111111")
        val merged = base.merge(StylePatch(clearColor = true, italic = true))
        assertNull(merged.color)
        assertTrue(merged.italic)
        assertTrue(merged.bold)
        assertEquals("Georgia", merged.fontFamily)
        assertEquals(18f, merged.fontSize)

        // A value and clear flag together treat clear as the stronger instruction.
        val cleared = base.merge(StylePatch(fontFamily = "Arial", clearFontFamily = true))
        assertNull(cleared.fontFamily)
    }

    @Test
    fun emptyActiveStyleMidSpanStillRoutesToStyledInsert() {
        val active = ActiveTypingStyle(RichStyle(bold = true))
        val midSpanStyle = RichStyle(bold = true)

        active.clear()
        assertTrue(active.style.isEmpty)
        assertTrue(active.shouldInsertStyled(midSpanStyle))
        assertFalse(active.shouldInsertStyled(RichStyle()))
    }

    @Test
    fun applyPatchArmsTypingAcrossCursorMoveUntilDisarmed() {
        val active = ActiveTypingStyle()
        assertFalse(active.isArmed)

        active.applyPatch(StylePatch(fontFamily = "Georgia", color = "#ef4444"))
        assertTrue(active.isArmed)

        active.disarm()
        assertFalse(active.isArmed)

        active.syncFrom(RichStyle())
        assertFalse(active.isArmed)
    }

    @Test
    fun pendingToolbarOverrideSurvivesUnstyledCursorTapsAndNewlines() {
        val active = ActiveTypingStyle()
        active.applyPatch(StylePatch(fontFamily = "Georgia", fontSize = 20f))
        assertTrue(active.hasExplicitOverride)

        // Tapping unstyled text or blank lines keeps the user's chosen toolbar style.
        active.disarm()
        active.syncOnCursorMove(RichStyle())
        assertEquals("Georgia", active.style.fontFamily)
        assertEquals(20f, active.style.fontSize)
        assertTrue(active.hasExplicitOverride)

        // Typing into a span adopts that span cleanly, then pressing Enter promotes override again.
        active.syncOnCursorMove(RichStyle(fontFamily = "Georgia", fontSize = 20f))
        assertFalse(active.hasExplicitOverride)
        active.promoteOverrideIfStyled()
        active.syncOnCursorMove(RichStyle())
        assertEquals("Georgia", active.style.fontFamily)
        assertEquals(20f, active.style.fontSize)

        // Clicking an existing differently styled word adopts that word's styles.
        active.syncOnCursorMove(RichStyle(bold = true, color = "#60a5fa"))
        assertTrue(active.style.bold)
        assertNull(active.style.fontFamily)
        assertFalse(active.hasExplicitOverride)

        // Restoring a tab snapshot preserves its override state.
        val saved = ActiveTypingStyle(RichStyle(italic = true), hasExplicitOverride = true).copy()
        active.restoreFrom(saved)
        active.syncOnCursorMove(RichStyle())
        assertTrue(active.style.italic)
        assertTrue(active.hasExplicitOverride)
    }
}
