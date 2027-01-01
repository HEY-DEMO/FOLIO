package app.folio.notes.rich

import org.junit.Assert.assertEquals
import org.junit.Test

class LiveBlockTransformTest {
    private fun sampleTransform(): LiveBlockTransform {
        val raw = "Hello <span style=\"color:#ef4444\">red</span> end"
        val spanInnerStart = raw.indexOf("red")
        val spanInnerEnd = spanInnerStart + "red".length
        val spanOuterStart = raw.indexOf("<span")
        val spanOuterEnd = raw.indexOf("</span>") + "</span>".length
        val lines = listOf(
            LiveLineInfo(
                rawStart = 0,
                rawEnd = raw.length,
                runs = listOf(
                    LiveRunSpan("Hello ", 0, 6, 0, 6),
                    LiveRunSpan("red", spanInnerStart, spanInnerEnd, spanOuterStart, spanOuterEnd),
                    LiveRunSpan(" end", spanOuterEnd, raw.length, spanOuterEnd, raw.length),
                ),
            ),
        )
        return LiveBlockTransform.build(raw, lines)
    }

    @Test
    fun hidesInlineMarkupAndMapsVisibleOffsetsToRaw() {
        val transform = sampleTransform()
        assertEquals("Hello red end", transform.visibleText)

        assertEquals(4, transform.visibleToRaw(4))

        val rawOuterStart = transform.rawText.indexOf("<span")
        val rawOuterEnd = transform.rawText.indexOf("</span>") + "</span>".length
        val rawInnerStart = transform.rawText.indexOf("red")
        assertEquals(rawOuterStart, transform.visibleToRaw(6))
        assertEquals(rawInnerStart + 1, transform.visibleToRaw(7))
        assertEquals(rawOuterEnd, transform.visibleToRaw(9))
        assertEquals(rawOuterEnd + 1, transform.visibleToRaw(10))

        assertEquals(6, transform.rawToVisible(rawOuterStart))
        assertEquals(7, transform.rawToVisible(rawInnerStart + 1))
        assertEquals(9, transform.rawToVisible(rawOuterEnd))
        assertEquals(10, transform.rawToVisible(rawOuterEnd + 1))
        assertEquals("Hello red end".length, transform.rawToVisible(transform.rawText.length))
    }

    @Test
    fun mapsVisibleEditsBackToRawMarkdownRanges() {
        val transform = sampleTransform()
        val rawOuterStart = transform.rawText.indexOf("<span")
        val rawOuterEnd = transform.rawText.indexOf("</span>") + "</span>".length
        val rawInnerStart = transform.rawText.indexOf("red")

        val appendAfterSpan = transform.mapVisibleEdit("Hello redX end")
        assertEquals(RawTextEdit(rawOuterEnd, rawOuterEnd, "X"), appendAfterSpan)

        val insertInsideSpan = transform.mapVisibleEdit("Hello reod end")
        assertEquals(RawTextEdit(rawInnerStart + 2, rawInnerStart + 2, "o"), insertInsideSpan)

        val deleteStyledText = transform.mapVisibleEdit("Hello  end")
        assertEquals(RawTextEdit(rawOuterStart, rawOuterEnd, ""), deleteStyledText)

        val unchanged = transform.mapVisibleEdit("Hello red end")
        assertEquals(null, unchanged)
    }

    @Test
    fun mapsTextAcrossLinesAndKeepsNewlineOffsets() {
        val raw = "First\n<span style=\"font-weight:bold\">Second</span>"
        val secondStart = raw.indexOf("Second")
        val secondOuterStart = raw.indexOf("<span")
        val secondOuterEnd = raw.length
        val lines = listOf(
            LiveLineInfo(0, 5, listOf(LiveRunSpan("First", 0, 5, 0, 5))),
            LiveLineInfo(
                rawStart = 6,
                rawEnd = raw.length,
                runs = listOf(
                    LiveRunSpan("Second", secondStart, secondStart + 6, secondOuterStart, secondOuterEnd),
                ),
            ),
        )
        val transform = LiveBlockTransform.build(raw, lines)
        assertEquals("First\nSecond", transform.visibleText)
        assertEquals(5, transform.visibleToRaw(5))
        assertEquals(6, transform.visibleToRaw(6))
        assertEquals(5, transform.rawToVisible(5))
        assertEquals(6, transform.rawToVisible(6))

        val appendSecondLine = transform.mapVisibleEdit("First\nSecond!")
        assertEquals(RawTextEdit(raw.length, raw.length, "!"), appendSecondLine)
    }
}
