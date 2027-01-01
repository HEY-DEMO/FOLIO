package app.folio.notes.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.RichBlockView
import app.folio.notes.rich.RichRunView
import app.folio.notes.rich.RichStyle
import uniffi.folio_ffi.FolioTokenKind

fun parseHexColor(hex: String?): Color? {
    if (hex == null) return null
    var cleaned = hex.trim().removePrefix("#")
    if (cleaned.length == 3) {
        cleaned = cleaned.map { "$it$it" }.joinToString("")
    }
    if (cleaned.length != 6 && cleaned.length != 8) return null
    val value = cleaned.toLongOrNull(16) ?: return null
    return if (cleaned.length == 6) Color(0xFF000000L or value) else Color(value)
}

fun fontFamilyForName(name: String?): FontFamily {
    val lower = name?.lowercase().orEmpty()
    return when {
        lower.contains("mono") || lower.contains("consolas") || lower.contains("menlo") ||
            lower.contains("cascadia") || lower.contains("courier") -> FontFamily.Monospace
        lower.contains("cursive") || lower.contains("script") -> FontFamily.Cursive
        lower.contains("georgia") || lower.contains("times") || lower.contains("serif") && !lower.contains("sans") ->
            FontFamily.Serif
        else -> FontFamily.SansSerif
    }
}

fun headingBoost(level: Int): Float = when (level) {
    1 -> 7f
    2 -> 4f
    3 -> 2f
    else -> 0f
}

fun RichRunView.spanStyle(
    palette: FolioPalette,
    defaultFontSize: Float,
    defaultFontFamily: String,
    headingLevel: Int = 0,
): SpanStyle {
    val tokenColor = palette.tokenColor(tokenKind)
    val explicitColor = parseHexColor(style.color)
    val explicitBackground = parseHexColor(style.backgroundColor)
    val background = explicitBackground ?: when (tokenKind) {
        FolioTokenKind.INLINE_CODE -> palette.syntax.inlineCodeBg
        FolioTokenKind.CODE_BLOCK -> palette.bgCodeBlock
        else -> null
    }
    val baseSize = style.fontSize ?: (defaultFontSize + headingBoost(headingLevel))
    val family = style.fontFamily?.let { fontFamilyForName(it) }
        ?: fontFamilyForName(defaultFontFamily)
    return SpanStyle(
        color = explicitColor ?: tokenColor,
        background = background ?: Color.Transparent,
        fontFamily = family,
        fontSize = baseSize.sp,
        fontWeight = if (bold || style.bold) FontWeight.Bold else FontWeight.Normal,
        fontStyle = if (italic || style.italic) FontStyle.Italic else FontStyle.Normal,
        textDecoration = if (style.underline) TextDecoration.Underline else TextDecoration.None,
    )
}

fun RichBlockView.toStyledAnnotatedString(
    palette: FolioPalette,
    defaultFontSize: Float,
    defaultFontFamily: String,
): AnnotatedString = buildAnnotatedString {
    lines.forEachIndexed { lineIdx, line ->
        if (lineIdx > 0) append('\n')
        line.runs.forEach { run ->
            val start = length
            append(run.text)
            val end = length
            if (end > start) {
                addStyle(
                    run.spanStyle(palette, defaultFontSize, defaultFontFamily, line.headingLevel),
                    start,
                    end,
                )
            }
        }
    }
}

fun RichStyle.typingSpanStyle(
    palette: FolioPalette,
    defaultFontSize: Float,
    defaultFontFamily: String,
): SpanStyle = RichRunView(
    text = "",
    style = this,
    tokenKind = FolioTokenKind.PLAIN,
    bold = bold,
    italic = italic,
    isHeading = false,
    rawStartUtf16 = 0,
    rawEndUtf16 = 0,
    outerStartUtf16 = 0,
    outerEndUtf16 = 0,
).spanStyle(palette, defaultFontSize, defaultFontFamily)
