package app.folio.notes.rich

/** One styled run emitted by the rich parser, with UTF-16 offsets relative to its block. */
data class LiveRunSpan(
    val text: String,
    val rawStart: Int,
    val rawEnd: Int,
    val outerStart: Int,
    val outerEnd: Int,
)

/** One raw Markdown line inside a text block, with UTF-16 offsets relative to the block. */
data class LiveLineInfo(
    val rawStart: Int,
    val rawEnd: Int,
    val runs: List<LiveRunSpan>,
)

/** Replacement of `rawText[start..end]` with `inserted`. */
data class RawTextEdit(
    val start: Int,
    val end: Int,
    val inserted: String,
)

/**
 * Converts a raw Markdown text block into visible text (inline span tags and `==` markers hidden)
 * and maps edits in visible coordinates back to raw Markdown ranges.
 */
class LiveBlockTransform private constructor(
    val rawText: String,
    val visibleText: String,
    private val visibleToRawOffsets: IntArray,
    private val rawToVisibleOffsets: IntArray,
) {
    fun visibleToRaw(offset: Int): Int =
        visibleToRawOffsets[offset.coerceIn(0, visibleText.length)]

    fun rawToVisible(offset: Int): Int =
        rawToVisibleOffsets[offset.coerceIn(0, rawText.length)]

    fun mapVisibleEdit(newVisibleText: String): RawTextEdit? {
        if (newVisibleText == visibleText) return null
        val old = visibleText
        var prefix = 0
        val maxPrefix = minOf(old.length, newVisibleText.length)
        while (prefix < maxPrefix && old[prefix] == newVisibleText[prefix]) prefix++
        var suffix = 0
        val maxSuffix = minOf(old.length - prefix, newVisibleText.length - prefix)
        while (
            suffix < maxSuffix &&
            old[old.length - 1 - suffix] == newVisibleText[newVisibleText.length - 1 - suffix]
        ) {
            suffix++
        }
        val oldStart = prefix
        val oldEnd = old.length - suffix
        val inserted = newVisibleText.substring(prefix, newVisibleText.length - suffix)
        return RawTextEdit(visibleToRaw(oldStart), visibleToRaw(oldEnd), inserted)
    }

    companion object {
        private data class RunPiece(
            val visStart: Int,
            val visEnd: Int,
            val rawStart: Int,
            val rawEnd: Int,
            val outerStart: Int,
            val outerEnd: Int,
        )

        private data class LineEnd(
            val rawEnd: Int,
            val visEnd: Int,
            val hasNewline: Boolean,
        )

        fun build(rawText: String, lines: List<LiveLineInfo>): LiveBlockTransform {
            val visible = StringBuilder()
            val runPieces = mutableListOf<RunPiece>()
            val lineEnds = mutableListOf<LineEnd>()
            val newlinePieces = mutableListOf<Pair<Int, Int>>() // visible index -> raw newline index

            lines.forEachIndexed { idx, line ->
                for (run in line.runs) {
                    val visStart = visible.length
                    visible.append(run.text)
                    val visEnd = visible.length
                    if (visEnd > visStart) {
                        runPieces.add(
                            RunPiece(
                                visStart = visStart,
                                visEnd = visEnd,
                                rawStart = run.rawStart,
                                rawEnd = run.rawEnd,
                                outerStart = run.outerStart,
                                outerEnd = run.outerEnd,
                            ),
                        )
                    }
                }
                val lineVisEnd = visible.length
                val hasNewline = idx < lines.lastIndex
                lineEnds.add(LineEnd(line.rawEnd, lineVisEnd, hasNewline))
                if (hasNewline) {
                    newlinePieces.add(lineVisEnd to line.rawEnd)
                    visible.append('\n')
                }
            }

            val visibleText = visible.toString()
            val v2r = IntArray(visibleText.length + 1) { -1 }
            for (p in runPieces) {
                v2r[p.visStart] = p.outerStart
                for (k in 1 until (p.visEnd - p.visStart)) {
                    v2r[p.visStart + k] = p.rawStart + k
                }
                v2r[p.visEnd] = p.outerEnd
            }
            for ((visPos, rawPos) in newlinePieces) {
                if (v2r[visPos] == -1) v2r[visPos] = rawPos
                if (visPos + 1 <= visibleText.length && v2r[visPos + 1] == -1) {
                    v2r[visPos + 1] = rawPos + 1
                }
            }
            if (v2r[visibleText.length] == -1) v2r[visibleText.length] = rawText.length
            for (i in v2r.indices) {
                if (v2r[i] == -1) v2r[i] = if (i > 0) v2r[i - 1] else 0
            }

            val r2v = IntArray(rawText.length + 1) { -1 }
            for (p in runPieces) {
                val from = p.outerStart.coerceIn(0, rawText.length)
                val to = p.outerEnd.coerceIn(0, rawText.length)
                for (r in from..to) {
                    val v = when {
                        r <= p.rawStart -> p.visStart
                        r >= p.rawEnd -> p.visEnd
                        else -> p.visStart + (r - p.rawStart)
                    }
                    if (r in r2v.indices) r2v[r] = v
                }
            }
            for (lineEnd in lineEnds) {
                if (lineEnd.hasNewline) {
                    val r = lineEnd.rawEnd
                    if (r in r2v.indices) r2v[r] = lineEnd.visEnd
                    if (r + 1 in r2v.indices && r2v[r + 1] == -1) {
                        r2v[r + 1] = lineEnd.visEnd + 1
                    }
                }
            }
            if (rawText.length in r2v.indices && r2v[rawText.length] == -1) {
                r2v[rawText.length] = visibleText.length
            }
            var last = 0
            for (i in r2v.indices) {
                if (r2v[i] == -1) {
                    r2v[i] = last
                } else {
                    last = r2v[i]
                }
            }

            return LiveBlockTransform(rawText, visibleText, v2r, r2v)
        }
    }
}
