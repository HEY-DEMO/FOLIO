package app.folio.notes.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.sp
import uniffi.folio_ffi.FolioHighlightSpan
import uniffi.folio_ffi.FolioTokenKind

@Immutable
data class SyntaxPalette(
    val plain: Color,
    val punctuation: Color,
    val heading: Color,
    val emphasis: Color,
    val inlineCodeFg: Color,
    val inlineCodeBg: Color,
    val codeBlock: Color,
    val blockquote: Color,
    val listMarker: Color,
    val linkLabel: Color,
    val linkUrl: Color,
)

@Immutable
data class FolioPalette(
    val isDark: Boolean,
    val bgCanvas: Color,
    val bgChrome: Color,
    val bgTabActive: Color,
    val bgTabHover: Color,
    val bgActiveLine: Color,
    val bgCodeBlock: Color,
    val bgSelection: Color,
    val bgModalBackdrop: Color,
    val borderHairline: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val accentPrimary: Color,
    val statusError: Color,
    val syntax: SyntaxPalette,
) {
    fun tokenColor(kind: FolioTokenKind): Color = when (kind) {
        FolioTokenKind.PLAIN -> syntax.plain
        FolioTokenKind.PUNCTUATION -> syntax.punctuation
        FolioTokenKind.HEADING -> syntax.heading
        FolioTokenKind.EMPHASIS, FolioTokenKind.STRONG -> syntax.emphasis
        FolioTokenKind.INLINE_CODE -> syntax.inlineCodeFg
        FolioTokenKind.CODE_BLOCK -> syntax.codeBlock
        FolioTokenKind.BLOCKQUOTE -> syntax.blockquote
        FolioTokenKind.LIST_MARKER -> syntax.listMarker
        FolioTokenKind.LINK_LABEL -> syntax.linkLabel
        FolioTokenKind.LINK_URL -> syntax.linkUrl
    }

    companion object {
        fun dark(): FolioPalette = FolioPalette(
            isDark = true,
            bgCanvas = Color(0xFF18181B),
            bgChrome = Color(0xFF1F1F24),
            bgTabActive = Color(0xFF27272E),
            bgTabHover = Color(0xFF23232A),
            bgActiveLine = Color(0xFF202027),
            bgCodeBlock = Color(0xFF1D1E24),
            bgSelection = Color(0x402563EB),
            bgModalBackdrop = Color(0x9909090B),
            borderHairline = Color(0xFF2B2B33),
            textPrimary = Color(0xFFE4E4E7),
            textSecondary = Color(0xFFA1A1AA),
            textMuted = Color(0xFF52525B),
            accentPrimary = Color(0xFF60A5FA),
            statusError = Color(0xFFF87171),
            syntax = SyntaxPalette(
                plain = Color(0xFFE4E4E7),
                punctuation = Color(0xFF52525B),
                heading = Color(0xFFC4B5FD),
                emphasis = Color(0xFFFCD34D),
                inlineCodeFg = Color(0xFF5EEAD4),
                inlineCodeBg = Color(0xFF232931),
                codeBlock = Color(0xFFD4D4D8),
                blockquote = Color(0xFF94A3B8),
                listMarker = Color(0xFF60A5FA),
                linkLabel = Color(0xFF60A5FA),
                linkUrl = Color(0xFF71717A),
            ),
        )

        fun light(): FolioPalette = FolioPalette(
            isDark = false,
            bgCanvas = Color(0xFFFAFAFA),
            bgChrome = Color(0xFFF1F2F4),
            bgTabActive = Color(0xFFFFFFFF),
            bgTabHover = Color(0xFFE9EAEE),
            bgActiveLine = Color(0xFFF0F4F8),
            bgCodeBlock = Color(0xFFF2F4F7),
            bgSelection = Color(0x302563EB),
            bgModalBackdrop = Color(0x6618181B),
            borderHairline = Color(0xFFE4E4E7),
            textPrimary = Color(0xFF18181B),
            textSecondary = Color(0xFF52525B),
            textMuted = Color(0xFFA1A1AA),
            accentPrimary = Color(0xFF2563EB),
            statusError = Color(0xFFDC2626),
            syntax = SyntaxPalette(
                plain = Color(0xFF18181B),
                punctuation = Color(0xFFA1A1AA),
                heading = Color(0xFF6D28D9),
                emphasis = Color(0xFFB45309),
                inlineCodeFg = Color(0xFF0F766E),
                inlineCodeBg = Color(0xFFE6F4F1),
                codeBlock = Color(0xFF27272A),
                blockquote = Color(0xFF475569),
                listMarker = Color(0xFF2563EB),
                linkLabel = Color(0xFF2563EB),
                linkUrl = Color(0xFF71717A),
            ),
        )
    }
}

class MarkdownVisualTransformation(
    private val spans: List<FolioHighlightSpan>,
    private val palette: FolioPalette,
) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val raw = text.text
        val len = raw.length
        val styled = buildAnnotatedString {
            append(raw)
            for (span in spans) {
                val start = span.startUtf16.toInt().coerceIn(0, len)
                val end = span.endUtf16.toInt().coerceIn(start, len)
                if (start >= end) continue
                val style = when (span.kind) {
                    FolioTokenKind.HEADING -> SpanStyle(
                        color = palette.syntax.heading,
                        fontWeight = FontWeight.Bold,
                    )
                    FolioTokenKind.STRONG -> SpanStyle(
                        color = palette.syntax.emphasis,
                        fontWeight = FontWeight.Bold,
                    )
                    FolioTokenKind.EMPHASIS -> SpanStyle(
                        color = palette.syntax.emphasis,
                        fontStyle = FontStyle.Italic,
                    )
                    FolioTokenKind.INLINE_CODE -> SpanStyle(
                        color = palette.syntax.inlineCodeFg,
                        background = palette.syntax.inlineCodeBg,
                        fontFamily = FontFamily.Monospace,
                    )
                    FolioTokenKind.CODE_BLOCK -> SpanStyle(
                        color = palette.syntax.codeBlock,
                        background = palette.bgCodeBlock,
                        fontFamily = FontFamily.Monospace,
                    )
                    FolioTokenKind.BLOCKQUOTE -> SpanStyle(
                        color = palette.syntax.blockquote,
                        fontStyle = FontStyle.Italic,
                    )
                    FolioTokenKind.PUNCTUATION -> SpanStyle(color = palette.syntax.punctuation)
                    FolioTokenKind.LIST_MARKER -> SpanStyle(
                        color = palette.syntax.listMarker,
                        fontWeight = FontWeight.SemiBold,
                    )
                    FolioTokenKind.LINK_LABEL -> SpanStyle(color = palette.syntax.linkLabel)
                    FolioTokenKind.LINK_URL -> SpanStyle(color = palette.syntax.linkUrl)
                    FolioTokenKind.PLAIN -> SpanStyle(color = palette.syntax.plain)
                }
                addStyle(style, start, end)
            }
        }
        return TransformedText(styled, OffsetMapping.Identity)
    }
}

private val FolioTypography = Typography(
    headlineSmall = TextStyle(
        fontSize = 22.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.Bold,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    titleSmall = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Medium,
    ),
    bodyLarge = TextStyle(
        fontSize = 15.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.Normal,
    ),
    bodyMedium = TextStyle(
        fontSize = 13.5.sp,
        lineHeight = 19.sp,
        fontWeight = FontWeight.Normal,
    ),
    labelLarge = TextStyle(
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    labelMedium = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
    ),
    labelSmall = TextStyle(
        fontSize = 11.sp,
        lineHeight = 14.sp,
        fontWeight = FontWeight.Medium,
    ),
)

@Composable
fun FolioMaterialTheme(
    palette: FolioPalette,
    content: @Composable () -> Unit,
) {
    val colorScheme = if (palette.isDark) {
        darkColorScheme(
            primary = palette.accentPrimary,
            onPrimary = Color(0xFF0A111F),
            primaryContainer = palette.accentPrimary.copy(alpha = 0.16f),
            onPrimaryContainer = palette.accentPrimary,
            secondary = palette.textSecondary,
            onSecondary = palette.bgCanvas,
            secondaryContainer = palette.bgTabActive,
            onSecondaryContainer = palette.textPrimary,
            background = palette.bgCanvas,
            onBackground = palette.textPrimary,
            surface = palette.bgCanvas,
            onSurface = palette.textPrimary,
            surfaceVariant = palette.bgChrome,
            onSurfaceVariant = palette.textSecondary,
            surfaceContainerLowest = palette.bgCanvas,
            surfaceContainerLow = palette.bgChrome,
            surfaceContainer = palette.bgChrome,
            surfaceContainerHigh = palette.bgTabActive,
            surfaceContainerHighest = palette.bgTabHover,
            outline = palette.borderHairline,
            outlineVariant = palette.borderHairline,
            error = palette.statusError,
            onError = Color.White,
        )
    } else {
        lightColorScheme(
            primary = palette.accentPrimary,
            onPrimary = Color.White,
            primaryContainer = palette.accentPrimary.copy(alpha = 0.12f),
            onPrimaryContainer = palette.accentPrimary,
            secondary = palette.textSecondary,
            onSecondary = Color.White,
            secondaryContainer = palette.bgTabActive,
            onSecondaryContainer = palette.textPrimary,
            background = palette.bgCanvas,
            onBackground = palette.textPrimary,
            surface = palette.bgCanvas,
            onSurface = palette.textPrimary,
            surfaceVariant = palette.bgChrome,
            onSurfaceVariant = palette.textSecondary,
            surfaceContainerLowest = palette.bgCanvas,
            surfaceContainerLow = palette.bgChrome,
            surfaceContainer = palette.bgChrome,
            surfaceContainerHigh = palette.bgTabActive,
            surfaceContainerHighest = palette.bgTabHover,
            outline = palette.borderHairline,
            outlineVariant = palette.borderHairline,
            error = palette.statusError,
            onError = Color.White,
        )
    }

    MaterialTheme(
        colorScheme = colorScheme,
        typography = FolioTypography,
        content = content,
    )
}
