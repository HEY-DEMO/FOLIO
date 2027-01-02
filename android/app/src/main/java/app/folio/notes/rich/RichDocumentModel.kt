package app.folio.notes.rich

import uniffi.folio_ffi.FolioBlockKind
import uniffi.folio_ffi.FolioCalloutKind
import uniffi.folio_ffi.FolioImageAlign
import uniffi.folio_ffi.FolioImageWrap
import uniffi.folio_ffi.FolioInlineStyle
import uniffi.folio_ffi.FolioInlineStylePatch
import uniffi.folio_ffi.FolioRichBlock
import uniffi.folio_ffi.FolioRichRun
import uniffi.folio_ffi.FolioTokenKind

fun FolioInlineStyle.toRichStyle(): RichStyle = RichStyle(
    fontFamily = fontFamily,
    fontSize = fontSize,
    bold = bold,
    italic = italic,
    underline = underline,
    color = color,
    backgroundColor = backgroundColor,
)

fun RichStyle.toFfiStyle(): FolioInlineStyle = FolioInlineStyle(
    fontFamily = fontFamily,
    fontSize = fontSize,
    bold = bold,
    italic = italic,
    underline = underline,
    color = color,
    backgroundColor = backgroundColor,
)

fun StylePatch.toFfiPatch(): FolioInlineStylePatch = FolioInlineStylePatch(
    fontFamily = fontFamily,
    fontFamilyClear = clearFontFamily,
    fontSize = fontSize,
    fontSizeClear = clearFontSize,
    bold = bold,
    italic = italic,
    underline = underline,
    color = color,
    colorClear = clearColor,
    backgroundColor = backgroundColor,
    backgroundColorClear = clearBackgroundColor,
)

data class RichRunView(
    val text: String,
    val style: RichStyle,
    val tokenKind: FolioTokenKind,
    val bold: Boolean,
    val italic: Boolean,
    val isHeading: Boolean,
    val rawStartUtf16: Int,
    val rawEndUtf16: Int,
    val outerStartUtf16: Int,
    val outerEndUtf16: Int,
)

data class RichLineView(
    val rawStartUtf16: Int,
    val rawEndUtf16: Int,
    val rawText: String,
    val runs: List<RichRunView>,
    val isHeading: Boolean,
    val headingLevel: Int,
    val isBlockquote: Boolean,
    val isCodeBlock: Boolean,
    val checklistChecked: Boolean? = null,
    val calloutKind: FolioCalloutKind? = null,
)

data class RichBlockView(
    val kind: FolioBlockKind,
    val startUtf16: Int,
    val endUtf16: Int,
    val lines: List<RichLineView>,
    val src: String? = null,
    val alt: String = "",
    val width: Int? = null,
    val height: Int? = null,
    val align: FolioImageAlign = FolioImageAlign.CENTER,
    val xPercent: Int = 50,
    val wrap: FolioImageWrap = FolioImageWrap.BREAK,
) {
    val isImage: Boolean get() = kind == FolioBlockKind.IMAGE

    fun toBlockSpan(): BlockSpan = BlockSpan(
        isImage = isImage,
        startUtf16 = startUtf16,
        endUtf16 = endUtf16,
        wrapSquare = isImage && wrap == FolioImageWrap.SQUARE,
    )

    fun rawBlockText(documentText: String): String {
        val start = startUtf16.coerceIn(0, documentText.length)
        val end = endUtf16.coerceIn(start, documentText.length)
        return documentText.substring(start, end)
    }

    fun liveTransform(documentText: String): LiveBlockTransform {
        val raw = rawBlockText(documentText)
        val lineInfos = lines.map { line ->
            LiveLineInfo(
                rawStart = line.rawStartUtf16 - startUtf16,
                rawEnd = line.rawEndUtf16 - startUtf16,
                runs = line.runs.map { run ->
                    LiveRunSpan(
                        text = run.text,
                        rawStart = run.rawStartUtf16 - startUtf16,
                        rawEnd = run.rawEndUtf16 - startUtf16,
                        outerStart = run.outerStartUtf16 - startUtf16,
                        outerEnd = run.outerEndUtf16 - startUtf16,
                    )
                },
            )
        }
        return LiveBlockTransform.build(raw, lineInfos)
    }
}

data class LiveCursorState(
    val blockStartUtf16: Int,
    val selectionStart: Int,
    val selectionEnd: Int,
)

private fun mapRun(run: FolioRichRun): RichRunView = RichRunView(
    text = run.text,
    style = run.style.toRichStyle(),
    tokenKind = run.kind,
    bold = run.bold,
    italic = run.italic,
    isHeading = run.isHeading,
    rawStartUtf16 = run.rawStartUtf16.toInt(),
    rawEndUtf16 = run.rawEndUtf16.toInt(),
    outerStartUtf16 = run.outerStartUtf16.toInt(),
    outerEndUtf16 = run.outerEndUtf16.toInt(),
)

fun mapRichBlocks(blocks: List<FolioRichBlock>): List<RichBlockView> = blocks.map { block ->
    RichBlockView(
        kind = block.kind,
        startUtf16 = block.startUtf16.toInt(),
        endUtf16 = block.endUtf16.toInt(),
        lines = block.lines.map { line ->
            RichLineView(
                rawStartUtf16 = line.rawStartUtf16.toInt(),
                rawEndUtf16 = line.rawEndUtf16.toInt(),
                rawText = line.rawText,
                runs = line.runs.map(::mapRun),
                isHeading = line.isHeading,
                headingLevel = line.headingLevel.toInt(),
                isBlockquote = line.isBlockquote,
                isCodeBlock = line.isCodeBlock,
                checklistChecked = line.checklistChecked,
                calloutKind = line.calloutKind,
            )
        },
        src = block.src,
        alt = block.alt.orEmpty(),
        width = block.width?.toInt(),
        height = block.height?.toInt(),
        align = block.align ?: FolioImageAlign.CENTER,
        xPercent = block.xPercent.toInt(),
        wrap = block.wrap ?: FolioImageWrap.BREAK,
    )
}

fun applyRawEdit(raw: String, edit: RawTextEdit): String {
    val start = edit.start.coerceIn(0, raw.length)
    val end = edit.end.coerceIn(start, raw.length)
    return raw.substring(0, start) + edit.inserted + raw.substring(end)
}
