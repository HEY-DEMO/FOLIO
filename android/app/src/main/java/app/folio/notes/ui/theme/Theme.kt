package app.folio.notes.ui.theme

import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.spring
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.folio_ffi.FolioHighlightSpan
import uniffi.folio_ffi.FolioNoteColor
import uniffi.folio_ffi.FolioTokenKind

object FolioShapes {
    val SmallRadius = 10.dp
    val CardRadius = 16.dp
    val FeedCardRadius = 20.dp
    val LargeRadius = 24.dp
    val SheetTopRadius = 28.dp

    val SmallShape = RoundedCornerShape(SmallRadius)
    val CardShape = RoundedCornerShape(CardRadius)
    val FeedCardShape = RoundedCornerShape(FeedCardRadius)
    val LargeShape = RoundedCornerShape(LargeRadius)
    val SheetShape = RoundedCornerShape(topStart = SheetTopRadius, topEnd = SheetTopRadius)
}

object FolioMotion {
    const val FastSpatialDamping = 0.6f
    const val FastSpatialStiffness = 800f
    const val DefaultSpatialDamping = 0.8f
    const val DefaultSpatialStiffness = 380f
    const val SlowSpatialDamping = 0.8f
    const val SlowSpatialStiffness = 200f

    fun <T> fastSpatial(): FiniteAnimationSpec<T> =
        spring(dampingRatio = FastSpatialDamping, stiffness = FastSpatialStiffness)

    fun <T> defaultSpatial(): FiniteAnimationSpec<T> =
        spring(dampingRatio = DefaultSpatialDamping, stiffness = DefaultSpatialStiffness)

    fun <T> slowSpatial(): FiniteAnimationSpec<T> =
        spring(dampingRatio = SlowSpatialDamping, stiffness = SlowSpatialStiffness)
}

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
    val bgListPane: Color,
    val bgCard: Color,
    val bgCardSelected: Color,
    val bgElevated: Color,
    val bgTabActive: Color,
    val bgTabHover: Color,
    val bgActiveLine: Color,
    val bgCodeBlock: Color,
    val bgSelection: Color,
    val bgModalBackdrop: Color,
    val borderHairline: Color,
    val borderSubtle: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val accentPrimary: Color,
    val accentSoft: Color,
    val accentOnPrimary: Color,
    val statusSuccess: Color,
    val statusWarning: Color,
    val statusError: Color,
    val diffAddedBg: Color,
    val diffRemovedBg: Color,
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

    fun moodTint(level: UByte): Color = when (level.toInt()) {
        1 -> if (isDark) Color(0x26EF4444) else Color(0xFFFEE2E2)
        2 -> if (isDark) Color(0x26F97316) else Color(0xFFFFEDD5)
        3 -> if (isDark) Color(0x26EAB308) else Color(0xFFFEF3C7)
        4 -> if (isDark) Color(0x2622C55E) else Color(0xFFDCFCE7)
        5 -> if (isDark) Color(0x263B82F6) else Color(0xFFDBEAFE)
        else -> accentSoft
    }

    fun labelAccent(color: FolioNoteColor): Color = when (color) {
        FolioNoteColor.RED -> if (isDark) Color(0xFFF87171) else Color(0xFFDC2626)
        FolioNoteColor.ORANGE -> if (isDark) Color(0xFFFB923C) else Color(0xFFEA580C)
        FolioNoteColor.YELLOW -> if (isDark) Color(0xFFFACC15) else Color(0xFFCA8A04)
        FolioNoteColor.GREEN -> if (isDark) Color(0xFF4ADE80) else Color(0xFF16A34A)
        FolioNoteColor.BLUE -> if (isDark) Color(0xFF60A5FA) else Color(0xFF2563EB)
        FolioNoteColor.PURPLE -> if (isDark) Color(0xFFC084FC) else Color(0xFF9333EA)
        FolioNoteColor.PINK -> if (isDark) Color(0xFFF472B6) else Color(0xFFDB2777)
        FolioNoteColor.GRAY -> if (isDark) Color(0xFF94A3B8) else Color(0xFF64748B)
    }

    fun labelSoftTint(color: FolioNoteColor): Color = when (color) {
        FolioNoteColor.RED -> if (isDark) Color(0x22F87171) else Color(0xFFFEE2E2)
        FolioNoteColor.ORANGE -> if (isDark) Color(0x22FB923C) else Color(0xFFFFEDD5)
        FolioNoteColor.YELLOW -> if (isDark) Color(0x22FACC15) else Color(0xFFFEF9C3)
        FolioNoteColor.GREEN -> if (isDark) Color(0x224ADE80) else Color(0xFFDCFCE7)
        FolioNoteColor.BLUE -> if (isDark) Color(0x2260A5FA) else Color(0xFFDBEAFE)
        FolioNoteColor.PURPLE -> if (isDark) Color(0x22C084FC) else Color(0xFFF3E8FF)
        FolioNoteColor.PINK -> if (isDark) Color(0x22F472B6) else Color(0xFFFCE7F3)
        FolioNoteColor.GRAY -> if (isDark) Color(0x2294A3B8) else Color(0xFFF1F5F9)
    }

    companion object {
        fun dark(): FolioPalette = FolioPalette(
            isDark = true,
            bgCanvas = Color(0xFF131418),
            bgChrome = Color(0xFF191B20),
            bgListPane = Color(0xFF16171C),
            bgCard = Color(0xFF1D1F26),
            bgCardSelected = Color(0xFF252834),
            bgElevated = Color(0xFF22252E),
            bgTabActive = Color(0xFF252834),
            bgTabHover = Color(0xFF232630),
            bgActiveLine = Color(0xFF1B1D24),
            bgCodeBlock = Color(0xFF181A21),
            bgSelection = Color(0x4D3B82F6),
            bgModalBackdrop = Color(0xA8090A0E),
            borderHairline = Color(0xFF292C36),
            borderSubtle = Color(0xFF22252E),
            textPrimary = Color(0xFFECEEF4),
            textSecondary = Color(0xFF9CA2B2),
            textMuted = Color(0xFF636978),
            accentPrimary = Color(0xFF5B9DF9),
            accentSoft = Color(0x245B9DF9),
            accentOnPrimary = Color(0xFF0B1324),
            statusSuccess = Color(0xFF34D399),
            statusWarning = Color(0xFFFBBF24),
            statusError = Color(0xFFF87171),
            diffAddedBg = Color(0x2610B981),
            diffRemovedBg = Color(0x26EF4444),
            syntax = SyntaxPalette(
                plain = Color(0xFFECEEF4),
                punctuation = Color(0xFF5E6474),
                heading = Color(0xFFC4B5FD),
                emphasis = Color(0xFFFCD34D),
                inlineCodeFg = Color(0xFF5EEAD4),
                inlineCodeBg = Color(0xFF202731),
                codeBlock = Color(0xFFD4D4D8),
                blockquote = Color(0xFF94A3B8),
                listMarker = Color(0xFF5B9DF9),
                linkLabel = Color(0xFF60A5FA),
                linkUrl = Color(0xFF727888),
            ),
        )

        fun light(): FolioPalette = FolioPalette(
            isDark = false,
            bgCanvas = Color(0xFFFAF9F6),
            bgChrome = Color(0xFFF2F1ED),
            bgListPane = Color(0xFFF6F5F1),
            bgCard = Color(0xFFFFFFFF),
            bgCardSelected = Color(0xFFFFFFFF),
            bgElevated = Color(0xFFFFFFFF),
            bgTabActive = Color(0xFFFFFFFF),
            bgTabHover = Color(0xFFEAE8E2),
            bgActiveLine = Color(0xFFF2F4F8),
            bgCodeBlock = Color(0xFFF1EFEA),
            bgSelection = Color(0x332563EB),
            bgModalBackdrop = Color(0x6614151A),
            borderHairline = Color(0xFFE5E3DC),
            borderSubtle = Color(0xFFEEECE6),
            textPrimary = Color(0xFF18191D),
            textSecondary = Color(0xFF5B606E),
            textMuted = Color(0xFF9297A4),
            accentPrimary = Color(0xFF2563EB),
            accentSoft = Color(0x1A2563EB),
            accentOnPrimary = Color(0xFFFFFFFF),
            statusSuccess = Color(0xFF059669),
            statusWarning = Color(0xFFD97706),
            statusError = Color(0xFFDC2626),
            diffAddedBg = Color(0x1F059669),
            diffRemovedBg = Color(0x1FDC2626),
            syntax = SyntaxPalette(
                plain = Color(0xFF18191D),
                punctuation = Color(0xFF9AA0AE),
                heading = Color(0xFF6D28D9),
                emphasis = Color(0xFFB45309),
                inlineCodeFg = Color(0xFF0F766E),
                inlineCodeBg = Color(0xFFE6F3F0),
                codeBlock = Color(0xFF27272A),
                blockquote = Color(0xFF475569),
                listMarker = Color(0xFF2563EB),
                linkLabel = Color(0xFF2563EB),
                linkUrl = Color(0xFF787E8C),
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
    headlineMedium = TextStyle(
        fontSize = 24.sp,
        lineHeight = 30.sp,
        fontWeight = FontWeight.Bold,
    ),
    headlineSmall = TextStyle(
        fontSize = 22.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.Bold,
    ),
    titleMedium = TextStyle(
        fontSize = 18.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    titleSmall = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Medium,
    ),
    bodyLarge = TextStyle(
        fontSize = 15.sp,
        lineHeight = 23.sp,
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

private val FolioM3Shapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = FolioShapes.SmallShape,
    medium = FolioShapes.CardShape,
    large = FolioShapes.LargeShape,
    extraLarge = RoundedCornerShape(FolioShapes.SheetTopRadius),
)

@Composable
fun FolioMaterialTheme(
    palette: FolioPalette,
    content: @Composable () -> Unit,
) {
    val colorScheme = if (palette.isDark) {
        darkColorScheme(
            primary = palette.accentPrimary,
            onPrimary = palette.accentOnPrimary,
            primaryContainer = palette.accentSoft,
            onPrimaryContainer = palette.accentPrimary,
            secondary = palette.textSecondary,
            onSecondary = palette.bgCanvas,
            secondaryContainer = palette.bgCardSelected,
            onSecondaryContainer = palette.textPrimary,
            background = palette.bgCanvas,
            onBackground = palette.textPrimary,
            surface = palette.bgCanvas,
            onSurface = palette.textPrimary,
            surfaceVariant = palette.bgCard,
            onSurfaceVariant = palette.textSecondary,
            surfaceContainerLowest = palette.bgCanvas,
            surfaceContainerLow = palette.bgListPane,
            surfaceContainer = palette.bgChrome,
            surfaceContainerHigh = palette.bgCard,
            surfaceContainerHighest = palette.bgElevated,
            outline = palette.borderHairline,
            outlineVariant = palette.borderSubtle,
            error = palette.statusError,
            onError = Color.White,
        )
    } else {
        lightColorScheme(
            primary = palette.accentPrimary,
            onPrimary = palette.accentOnPrimary,
            primaryContainer = palette.accentSoft,
            onPrimaryContainer = palette.accentPrimary,
            secondary = palette.textSecondary,
            onSecondary = Color.White,
            secondaryContainer = palette.bgCardSelected,
            onSecondaryContainer = palette.textPrimary,
            background = palette.bgCanvas,
            onBackground = palette.textPrimary,
            surface = palette.bgCanvas,
            onSurface = palette.textPrimary,
            surfaceVariant = palette.bgCard,
            onSurfaceVariant = palette.textSecondary,
            surfaceContainerLowest = palette.bgCanvas,
            surfaceContainerLow = palette.bgListPane,
            surfaceContainer = palette.bgChrome,
            surfaceContainerHigh = palette.bgCard,
            surfaceContainerHighest = palette.bgElevated,
            outline = palette.borderHairline,
            outlineVariant = palette.borderSubtle,
            error = palette.statusError,
            onError = Color.White,
        )
    }

    MaterialTheme(
        colorScheme = colorScheme,
        typography = FolioTypography,
        shapes = FolioM3Shapes,
        content = content,
    )
}
