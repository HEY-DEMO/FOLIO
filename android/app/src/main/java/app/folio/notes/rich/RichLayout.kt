package app.folio.notes.rich

/** Horizontal span available for text on one visual line beside a Memory image. */
data class WrapRegion(
    val xStart: Float,
    val maxWidth: Float,
)

/**
 * Computes the free horizontal regions beside a Memory image in Square wrap mode.
 * Mirrors `core::markdown::layout::square_wrap_regions`.
 */
fun squareWrapRegions(
    containerWidth: Float,
    imageWidth: Float,
    xPercent: Int,
    gutter: Float,
): List<WrapRegion> {
    val container = containerWidth.coerceAtLeast(0f)
    if (container <= 0f) return emptyList()
    if (imageWidth <= 0f) return listOf(WrapRegion(0f, container))
    val w = imageWidth.coerceAtMost(container)
    val pct = xPercent.coerceIn(0, 100) / 100f
    val free = (container - w).coerceAtLeast(0f)
    val imgLeft = free * pct
    val imgRight = imgLeft + w
    val regions = mutableListOf<WrapRegion>()
    val leftWidth = (imgLeft - gutter).coerceAtLeast(0f)
    if (leftWidth >= 1f) regions.add(WrapRegion(0f, leftWidth))
    val rightStart = imgRight + gutter
    val rightWidth = (container - rightStart).coerceAtLeast(0f)
    if (rightWidth >= 1f) regions.add(WrapRegion(rightStart, rightWidth))
    return regions
}

/** Display width used for a square-wrapped Memory image. */
fun squareImageDisplayWidth(containerWidth: Float, requestedWidth: Float?): Float {
    val container = containerWidth.coerceAtLeast(0f)
    val base = requestedWidth ?: 360f
    return base.coerceAtMost(container * 0.6f).coerceAtLeast(120f)
}

/** Minimal block description needed to plan row grouping. */
data class BlockSpan(
    val isImage: Boolean,
    val startUtf16: Int,
    val endUtf16: Int,
    val wrapSquare: Boolean = false,
    val hasTableOrCode: Boolean = false,
)

fun canSideBySideSquareWrap(
    innerWidthDp: Float,
    imageWidthDp: Float,
    minSideTextDp: Float = 120f,
    gutterDp: Float = 10f,
): Boolean = (innerWidthDp - imageWidthDp - gutterDp) >= minSideTextDp

sealed interface BlockGroup {
    data class Single(val index: Int) : BlockGroup
    data class SquareWrap(val imageIndex: Int, val textIndex: Int) : BlockGroup
}

/**
 * Pairs a Square-wrapped image block with the text block that immediately follows it,
 * unless the text block contains a table/code card that needs full width.
 */
fun groupBlocksForWrap(blocks: List<BlockSpan>): List<BlockGroup> {
    val groups = mutableListOf<BlockGroup>()
    var i = 0
    while (i < blocks.size) {
        val block = blocks[i]
        val next = blocks.getOrNull(i + 1)
        if (block.isImage && block.wrapSquare && next != null && !next.isImage && !next.hasTableOrCode) {
            groups.add(BlockGroup.SquareWrap(imageIndex = i, textIndex = i + 1))
            i += 2
        } else {
            groups.add(BlockGroup.Single(index = i))
            i += 1
        }
    }
    return groups
}

/** Converts a horizontal touch drag delta in pixels into a clamped 0..100 `xPercent`. */
fun dragXPercent(currentPercent: Int, deltaPx: Float, freeWidthPx: Float): Int {
    if (freeWidthPx <= 0.5f) return currentPercent.coerceIn(0, 100)
    val next = currentPercent.coerceIn(0, 100) + (deltaPx / freeWidthPx) * 100f
    return kotlin.math.round(next).toInt().coerceIn(0, 100)
}

enum class MemoryResizeHandle {
    TOP,
    BOTTOM,
    LEFT,
    RIGHT,
    TOP_LEFT,
    TOP_RIGHT,
    BOTTOM_LEFT,
    BOTTOM_RIGHT,
}

const val MEMORY_MIN_WIDTH = 120f
const val MEMORY_MIN_HEIGHT = 80f
const val MEMORY_MAX_HEIGHT = 900f

data class MemoryResizeResult(
    val width: Int,
    val height: Int?,
)

/**
 * Computes target `(width, height)` in dp for horizontal, vertical, or diagonal Memory drags.
 * Mirrors `folio_core::core::markdown::layout::compute_memory_resize`.
 */
fun computeMemoryResize(
    handle: MemoryResizeHandle,
    startWidth: Float,
    startHeight: Float,
    startHasCustomHeight: Boolean,
    dx: Float,
    dy: Float,
    maxWidth: Float,
): MemoryResizeResult {
    val hiW = maxWidth.coerceAtLeast(MEMORY_MIN_WIDTH)
    val baseW = startWidth.coerceIn(MEMORY_MIN_WIDTH, hiW)
    val baseH = startHeight.coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)

    return when (handle) {
        MemoryResizeHandle.RIGHT -> MemoryResizeResult(
            width = kotlin.math.round((baseW + dx).coerceIn(MEMORY_MIN_WIDTH, hiW)).toInt(),
            height = kotlin.math.round(baseH).toInt(),
        )
        MemoryResizeHandle.LEFT -> MemoryResizeResult(
            width = kotlin.math.round((baseW - dx).coerceIn(MEMORY_MIN_WIDTH, hiW)).toInt(),
            height = kotlin.math.round(baseH).toInt(),
        )
        MemoryResizeHandle.BOTTOM -> MemoryResizeResult(
            width = kotlin.math.round(baseW).toInt(),
            height = kotlin.math.round((baseH + dy).coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)).toInt(),
        )
        MemoryResizeHandle.TOP -> MemoryResizeResult(
            width = kotlin.math.round(baseW).toInt(),
            height = kotlin.math.round((baseH - dy).coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)).toInt(),
        )
        MemoryResizeHandle.TOP_LEFT,
        MemoryResizeHandle.TOP_RIGHT,
        MemoryResizeHandle.BOTTOM_LEFT,
        MemoryResizeHandle.BOTTOM_RIGHT -> {
            val sdx = if (handle == MemoryResizeHandle.TOP_RIGHT || handle == MemoryResizeHandle.BOTTOM_RIGHT) dx else -dx
            val sdy = if (handle == MemoryResizeHandle.BOTTOM_LEFT || handle == MemoryResizeHandle.BOTTOM_RIGHT) dy else -dy
            val denom = (baseW * baseW + baseH * baseH).coerceAtLeast(1f)
            val proj = (sdx * baseW + sdy * baseH) / denom
            val minScale = maxOf(MEMORY_MIN_WIDTH / baseW, MEMORY_MIN_HEIGHT / baseH)
            val maxScale = minOf(hiW / baseW, MEMORY_MAX_HEIGHT / baseH).coerceAtLeast(minScale)
            val scale = (1f + proj).coerceIn(minScale, maxScale)
            val nextW = kotlin.math.round((baseW * scale).coerceIn(MEMORY_MIN_WIDTH, hiW)).toInt()
            val nextH = if (startHasCustomHeight) {
                kotlin.math.round((baseH * scale).coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)).toInt()
            } else {
                null
            }
            MemoryResizeResult(width = nextW, height = nextH)
        }
    }
}
