package app.folio.notes.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemeTokensTest {
    @Test
    fun darkAndLightPalettesExposeTonalSurfacesAndExpressiveMotion() {
        val dark = FolioPalette.dark()
        assertEquals(Color(0xFF131418), dark.bgCanvas)
        assertEquals(Color(0xFF191B20), dark.bgChrome)
        assertEquals(Color(0xFF16171C), dark.bgListPane)
        assertEquals(Color(0xFF1D1F26), dark.bgCard)
        assertEquals(Color(0xFF22252E), dark.bgElevated)
        assertEquals(Color(0xFF5B9DF9), dark.accentPrimary)
        assertEquals(Color(0xFF34D399), dark.statusSuccess)
        assertEquals(Color(0xFFFBBF24), dark.statusWarning)

        val light = FolioPalette.light()
        assertEquals(Color(0xFFFAF9F6), light.bgCanvas)
        assertEquals(Color(0xFFF2F1ED), light.bgChrome)
        assertEquals(Color(0xFFF6F5F1), light.bgListPane)
        assertEquals(Color(0xFFFFFFFF), light.bgCard)
        assertEquals(Color(0xFF2563EB), light.accentPrimary)
        assertNotEquals(dark.moodTint(1u), dark.moodTint(5u))

        assertEquals(0.6f, FolioMotion.FastSpatialDamping, 0.001f)
        assertEquals(800f, FolioMotion.FastSpatialStiffness, 0.001f)
        assertEquals(0.8f, FolioMotion.DefaultSpatialDamping, 0.001f)
        assertEquals(380f, FolioMotion.DefaultSpatialStiffness, 0.001f)
        assertTrue(FolioShapes.CardRadius >= 16.dp)
        assertEquals(28.dp, FolioShapes.SheetTopRadius)
    }
}
