package app.folio.notes.rich

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RichLayoutTest {
    @Test
    fun squareWrapRegionsSlideImageAcrossFreeSpace() {
        val centered = squareWrapRegions(containerWidth = 400f, imageWidth = 160f, xPercent = 50, gutter = 10f)
        assertEquals(2, centered.size)
        assertEquals(0f, centered[0].xStart, 0.01f)
        assertEquals(110f, centered[0].maxWidth, 0.01f)
        assertEquals(290f, centered[1].xStart, 0.01f)
        assertEquals(110f, centered[1].maxWidth, 0.01f)

        val left = squareWrapRegions(400f, 160f, 0, 10f)
        assertEquals(1, left.size)
        assertEquals(170f, left[0].xStart, 0.01f)
        assertEquals(230f, left[0].maxWidth, 0.01f)

        val quarter = squareWrapRegions(400f, 160f, 25, 10f)
        assertEquals(2, quarter.size)
        assertEquals(50f, quarter[0].maxWidth, 0.01f)
        assertEquals(230f, quarter[1].xStart, 0.01f)
        assertEquals(170f, quarter[1].maxWidth, 0.01f)

        val right = squareWrapRegions(400f, 160f, 100, 10f)
        assertEquals(1, right.size)
        assertEquals(230f, right[0].maxWidth, 0.01f)

        // Full-width image leaves no room beside it, so text breaks instead.
        assertTrue(squareWrapRegions(400f, 400f, 50, 10f).isEmpty())
        assertTrue(squareWrapRegions(0f, 160f, 50, 10f).isEmpty())
    }

    @Test
    fun groupBlocksPairsSquareImagesWithTheFollowingTextBlock() {
        val blocks = listOf(
            BlockSpan(isImage = true, startUtf16 = 0, endUtf16 = 10, wrapSquare = true),
            BlockSpan(isImage = false, startUtf16 = 12, endUtf16 = 30),
            BlockSpan(isImage = true, startUtf16 = 32, endUtf16 = 42, wrapSquare = false),
            BlockSpan(isImage = false, startUtf16 = 44, endUtf16 = 60),
            BlockSpan(isImage = true, startUtf16 = 62, endUtf16 = 72, wrapSquare = true),
        )
        assertEquals(
            listOf(
                BlockGroup.SquareWrap(imageIndex = 0, textIndex = 1),
                BlockGroup.Single(index = 2),
                BlockGroup.Single(index = 3),
                BlockGroup.Single(index = 4),
            ),
            groupBlocksForWrap(blocks),
        )

        // A square image followed by another image stays a single block.
        val imageAfterImage = listOf(
            BlockSpan(isImage = true, startUtf16 = 0, endUtf16 = 10, wrapSquare = true),
            BlockSpan(isImage = true, startUtf16 = 12, endUtf16 = 22, wrapSquare = false),
        )
        assertEquals(
            listOf(BlockGroup.Single(index = 0), BlockGroup.Single(index = 1)),
            groupBlocksForWrap(imageAfterImage),
        )

        // A square image followed by a table/code block breaks instead of squishing it beside the image.
        val tableAfterImage = listOf(
            BlockSpan(isImage = true, startUtf16 = 0, endUtf16 = 10, wrapSquare = true),
            BlockSpan(isImage = false, startUtf16 = 12, endUtf16 = 40, hasTableOrCode = true),
        )
        assertEquals(
            listOf(BlockGroup.Single(index = 0), BlockGroup.Single(index = 1)),
            groupBlocksForWrap(tableAfterImage),
        )
    }

    @Test
    fun canSideBySideSquareWrapRequiresMinimumReadableTextColumn() {
        assertTrue(canSideBySideSquareWrap(innerWidthDp = 400f, imageWidthDp = 200f))
        assertTrue(!canSideBySideSquareWrap(innerWidthDp = 320f, imageWidthDp = 240f))
    }

    @Test
    fun squareImageDisplayWidthClampsToSixtyPercentAndMinimum() {
        assertEquals(240f, squareImageDisplayWidth(containerWidth = 400f, requestedWidth = null), 0.01f)
        assertEquals(120f, squareImageDisplayWidth(400f, 120f), 0.01f)
        assertEquals(120f, squareImageDisplayWidth(400f, 50f), 0.01f)
        assertEquals(180f, squareImageDisplayWidth(containerWidth = 300f, requestedWidth = null), 0.01f)
    }

    @Test
    fun dragXPercentSlidesAcrossFreeWidthAndClamps() {
        assertEquals(75, dragXPercent(currentPercent = 50, deltaPx = 50f, freeWidthPx = 200f))
        assertEquals(0, dragXPercent(currentPercent = 20, deltaPx = -200f, freeWidthPx = 200f))
        assertEquals(100, dragXPercent(currentPercent = 80, deltaPx = 200f, freeWidthPx = 200f))
        assertEquals(50, dragXPercent(currentPercent = 50, deltaPx = 40f, freeWidthPx = 0f))
    }

    @Test
    fun computeMemoryResizeSupportsHorizontalVerticalAndDiagonalHandles() {
        assertEquals(
            MemoryResizeResult(width = 360, height = 200),
            computeMemoryResize(MemoryResizeHandle.RIGHT, 300f, 200f, false, 60f, 45f, 720f),
        )
        assertEquals(
            MemoryResizeResult(width = 350, height = 200),
            computeMemoryResize(MemoryResizeHandle.LEFT, 300f, 200f, true, -50f, 20f, 720f),
        )
        assertEquals(
            MemoryResizeResult(width = 300, height = 320),
            computeMemoryResize(MemoryResizeHandle.BOTTOM, 300f, 200f, false, 40f, 120f, 720f),
        )
        assertEquals(
            MemoryResizeResult(width = 300, height = 80),
            computeMemoryResize(MemoryResizeHandle.TOP, 300f, 150f, false, 0f, 120f, 720f),
        )
        assertEquals(
            MemoryResizeResult(width = 450, height = null),
            computeMemoryResize(MemoryResizeHandle.BOTTOM_RIGHT, 300f, 200f, false, 150f, 100f, 720f),
        )
        assertEquals(
            MemoryResizeResult(width = 450, height = 300),
            computeMemoryResize(MemoryResizeHandle.TOP_LEFT, 300f, 200f, true, -150f, -100f, 720f),
        )
    }
}
