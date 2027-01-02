package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AddPhotoAlternate
import androidx.compose.material.icons.rounded.BorderColor
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.FormatBold
import androidx.compose.material.icons.rounded.FormatClear
import androidx.compose.material.icons.rounded.FormatItalic
import androidx.compose.material.icons.rounded.FormatUnderlined
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.RichStyle
import app.folio.notes.rich.StylePatch
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes
import app.folio.notes.ui.theme.parseHexColor
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

enum class ToolbarMenu {
    FONT,
    SIZE,
    TEXT_COLOR,
    HIGHLIGHT,
}

data class HsvColor(
    val hueDeg: Float,
    val saturation: Float,
    val value: Float,
)

fun hsvToRgbTriple(hsv: HsvColor): Triple<Int, Int, Int> {
    val h = ((hsv.hueDeg % 360f) + 360f) % 360f
    val s = hsv.saturation.coerceIn(0f, 1f)
    val v = hsv.value.coerceIn(0f, 1f)
    val c = v * s
    val x = c * (1f - abs(((h / 60f) % 2f) - 1f))
    val m = v - c
    val (r1, g1, b1) = when {
        h < 60f -> Triple(c, x, 0f)
        h < 120f -> Triple(x, c, 0f)
        h < 180f -> Triple(0f, c, x)
        h < 240f -> Triple(0f, x, c)
        h < 300f -> Triple(x, 0f, c)
        else -> Triple(c, 0f, x)
    }
    return Triple(
        ((r1 + m) * 255f).roundToInt().coerceIn(0, 255),
        ((g1 + m) * 255f).roundToInt().coerceIn(0, 255),
        ((b1 + m) * 255f).roundToInt().coerceIn(0, 255),
    )
}

fun hsvToHex(hsv: HsvColor): String {
    val (r, g, b) = hsvToRgbTriple(hsv)
    return "#%02x%02x%02x".format(r, g, b)
}

fun hsvToRgbInt(hsv: HsvColor): Int {
    val (r, g, b) = hsvToRgbTriple(hsv)
    return (0xFF shl 24) or (r shl 16) or (g shl 8) or b
}

fun rgbToHsv(r: Int, g: Int, b: Int): HsvColor {
    val rf = r.coerceIn(0, 255) / 255f
    val gf = g.coerceIn(0, 255) / 255f
    val bf = b.coerceIn(0, 255) / 255f
    val maxVal = max(rf, max(gf, bf))
    val minVal = min(rf, min(gf, bf))
    val delta = maxVal - minVal
    val hue = if (delta <= 1e-6f) {
        0f
    } else if (abs(maxVal - rf) <= 1e-6f) {
        val raw = ((gf - bf) / delta) % 6f
        60f * (if (raw < 0f) raw + 6f else raw)
    } else if (abs(maxVal - gf) <= 1e-6f) {
        60f * (((bf - rf) / delta) + 2f)
    } else {
        60f * (((rf - gf) / delta) + 4f)
    }
    val sat = if (maxVal <= 1e-6f) 0f else delta / maxVal
    return HsvColor(if (hue >= 360f) 0f else hue, sat.coerceIn(0f, 1f), maxVal.coerceIn(0f, 1f))
}

fun hexToHsv(hex: String): HsvColor? {
    val clean = hex.trim().removePrefix("#")
    val (r, g, b) = when (clean.length) {
        3 -> {
            val r = clean.substring(0, 1).toIntOrNull(16) ?: return null
            val g = clean.substring(1, 2).toIntOrNull(16) ?: return null
            val b = clean.substring(2, 3).toIntOrNull(16) ?: return null
            Triple((r shl 4) or r, (g shl 4) or g, (b shl 4) or b)
        }
        6, 8 -> {
            val r = clean.substring(0, 2).toIntOrNull(16) ?: return null
            val g = clean.substring(2, 4).toIntOrNull(16) ?: return null
            val b = clean.substring(4, 6).toIntOrNull(16) ?: return null
            Triple(r, g, b)
        }
        else -> return null
    }
    return rgbToHsv(r, g, b)
}

fun wheelOffsetToHueSat(dx: Float, dy: Float, radius: Float): Pair<Float, Float> {
    if (radius <= 1e-6f) return 0f to 0f
    val dist = hypot(dx, dy)
    val sat = (dist / radius).coerceIn(0f, 1f)
    var hue = (atan2(dy.toDouble(), dx.toDouble()) * 180.0 / PI).toFloat()
    if (hue < 0f) hue += 360f
    return (if (hue >= 360f) 0f else hue) to sat
}

fun hueSatToWheelOffset(hueDeg: Float, saturation: Float, radius: Float): Pair<Float, Float> {
    val rad = (hueDeg * PI / 180.0)
    val r = saturation.coerceIn(0f, 1f) * max(radius, 0f)
    return (r * cos(rad)).toFloat() to (r * sin(rad)).toFloat()
}

data class FormatBarDisplayState(
    val activeFontLabel: String,
    val sizeLabel: String,
    val sizePx: Float,
    val isBold: Boolean,
    val isItalic: Boolean,
    val isUnderline: Boolean,
)

fun clampPickerFontSize(sizePx: Float): Float = sizePx.coerceIn(10f, 48f)

fun formatBarDisplayState(
    activeStyle: RichStyle,
    defaultFontFamily: String,
    defaultFontSize: Float,
): FormatBarDisplayState {
    val font = activeStyle.fontFamily ?: defaultFontFamily
    val size = clampPickerFontSize(activeStyle.fontSize ?: defaultFontSize)
    return FormatBarDisplayState(
        activeFontLabel = font,
        sizeLabel = "${size.roundToInt()}px",
        sizePx = size,
        isBold = activeStyle.bold,
        isItalic = activeStyle.italic,
        isUnderline = activeStyle.underline,
    )
}

private val FONT_FAMILIES = listOf(
    "Monospace",
    "Sans Serif",
    "Serif",
    "Cursive",
    "Cascadia Mono",
    "Consolas",
    "Segoe UI",
    "Georgia",
    "Times New Roman",
    "Menlo",
    "Arial",
    "Roboto",
)

private val FONT_SIZE_PRESETS = listOf(12f, 15f, 18f, 22f, 28f, 36f)

private val TEXT_COLOR_SWATCHES = listOf(
    "Default" to null,
    "Ink" to "#18181b",
    "Slate" to "#475569",
    "Light" to "#e4e4e7",
    "Blue" to "#60a5fa",
    "Sky" to "#38bdf8",
    "Teal" to "#2dd4bf",
    "Emerald" to "#34d399",
    "Lime" to "#a3e635",
    "Amber" to "#fbbf24",
    "Orange" to "#fb923c",
    "Coral" to "#f87171",
    "Rose" to "#fb7185",
    "Pink" to "#f472b6",
    "Violet" to "#c084fc",
    "Indigo" to "#818cf8",
)

private val HIGHLIGHT_SWATCHES = listOf(
    "None" to null,
    "Yellow" to "#fef08a",
    "Mint" to "#bbf7d0",
    "Sky" to "#bae6fd",
    "Lavender" to "#e9d5ff",
    "Rose" to "#fecdd3",
    "Peach" to "#fed7aa",
    "Lime" to "#d9f99d",
    "Teal" to "#99f6e4",
    "Fuchsia" to "#f5d0fe",
    "Sand" to "#fde68a",
    "Ice" to "#e0f2fe",
)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun RichFormatToolbar(
    palette: FolioPalette,
    activeStyle: RichStyle,
    rawMode: Boolean,
    defaultFontFamily: String,
    defaultFontSize: Float,
    onApplyPatch: (StylePatch) -> Unit,
    onClearStyle: () -> Unit,
    onInsertImage: () -> Unit,
    onToggleRawMode: () -> Unit,
) {
    var openSheet by remember { mutableStateOf<ToolbarMenu?>(null) }
    val display = formatBarDisplayState(activeStyle, defaultFontFamily, defaultFontSize)

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = CircleShape,
            color = palette.bgElevated,
            shadowElevation = 6.dp,
            border = BorderStroke(1.dp, palette.borderSubtle),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PillChip(
                    palette = palette,
                    label = display.activeFontLabel,
                    active = openSheet == ToolbarMenu.FONT,
                    onClick = { openSheet = ToolbarMenu.FONT },
                )
                PillChip(
                    palette = palette,
                    label = display.sizeLabel,
                    active = openSheet == ToolbarMenu.SIZE,
                    onClick = { openSheet = ToolbarMenu.SIZE },
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.FormatBold,
                    contentDescription = "Bold",
                    active = display.isBold,
                    onClick = { onApplyPatch(StylePatch.toggleBold(activeStyle)) },
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.FormatItalic,
                    contentDescription = "Italic",
                    active = display.isItalic,
                    onClick = { onApplyPatch(StylePatch.toggleItalic(activeStyle)) },
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.FormatUnderlined,
                    contentDescription = "Underline",
                    active = display.isUnderline,
                    onClick = { onApplyPatch(StylePatch.toggleUnderline(activeStyle)) },
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.Palette,
                    contentDescription = "Text Color",
                    active = openSheet == ToolbarMenu.TEXT_COLOR,
                    onClick = { openSheet = ToolbarMenu.TEXT_COLOR },
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.BorderColor,
                    contentDescription = "Highlight",
                    active = openSheet == ToolbarMenu.HIGHLIGHT,
                    onClick = { openSheet = ToolbarMenu.HIGHLIGHT },
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.FormatClear,
                    contentDescription = "Clear Formatting",
                    active = false,
                    onClick = onClearStyle,
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.AddPhotoAlternate,
                    contentDescription = "Add Memory",
                    active = false,
                    onClick = onInsertImage,
                )
                PillIconChip(
                    palette = palette,
                    icon = Icons.Rounded.Code,
                    contentDescription = if (rawMode) "Switch to Live View" else "Switch to Raw Markdown",
                    active = rawMode,
                    onClick = onToggleRawMode,
                )
            }
        }
    }

    val sheetType = openSheet ?: return
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = { openSheet = null },
        sheetState = sheetState,
        shape = FolioShapes.SheetShape,
        containerColor = palette.bgElevated,
        contentColor = palette.textPrimary,
    ) {
        when (sheetType) {
            ToolbarMenu.FONT -> {
                var query by remember { mutableStateOf("") }
                val filtered = FONT_FAMILIES.filter {
                    query.isBlank() || it.contains(query, ignoreCase = true)
                }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .padding(horizontal = 20.dp)
                        .padding(bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "Font Family",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    OutlinedTextField(
                        value = query,
                        onValueChange = { query = it },
                        singleLine = true,
                        leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                        placeholder = { Text("Search fonts…") },
                        shape = FolioShapes.SmallShape,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(260.dp)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        filtered.forEach { family ->
                            val selected = display.activeFontLabel.equals(family, ignoreCase = true)
                            ListItem(
                                headlineContent = {
                                    Text(
                                        text = family,
                                        color = if (selected) palette.accentPrimary else palette.textPrimary,
                                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                },
                                trailingContent = {
                                    if (selected) {
                                        Icon(Icons.Rounded.Check, contentDescription = null, tint = palette.accentPrimary)
                                    }
                                },
                                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                                modifier = Modifier
                                    .clip(FolioShapes.SmallShape)
                                    .clickable {
                                        onApplyPatch(StylePatch.setFontFamily(family))
                                        openSheet = null
                                    },
                            )
                        }
                    }
                }
            }

            ToolbarMenu.SIZE -> {
                var sliderSize by remember(display.sizePx) { mutableFloatStateOf(display.sizePx) }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .padding(horizontal = 20.dp)
                        .padding(bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Font Size",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "${sliderSize.roundToInt()} px",
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.accentPrimary,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    Slider(
                        value = sliderSize,
                        onValueChange = { sliderSize = clampPickerFontSize(it) },
                        onValueChangeFinished = {
                            onApplyPatch(StylePatch.setFontSize(sliderSize.roundToInt().toFloat()))
                        },
                        valueRange = 10f..48f,
                        colors = SliderDefaults.colors(
                            thumbColor = palette.accentPrimary,
                            activeTrackColor = palette.accentPrimary,
                            inactiveTrackColor = palette.borderSubtle,
                        ),
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FONT_SIZE_PRESETS.forEach { preset ->
                            val selected = sliderSize.roundToInt() == preset.toInt()
                            FilterChip(
                                selected = selected,
                                onClick = {
                                    sliderSize = preset
                                    onApplyPatch(StylePatch.setFontSize(preset))
                                    openSheet = null
                                },
                                label = { Text("${preset.toInt()} px") },
                                colors = FilterChipDefaults.filterChipColors(
                                    selectedContainerColor = palette.accentSoft,
                                    selectedLabelColor = palette.accentPrimary,
                                ),
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End,
                    ) {
                        TextButton(onClick = { openSheet = null }) { Text("Close") }
                        Spacer(modifier = Modifier.size(8.dp))
                        Button(
                            onClick = {
                                onApplyPatch(StylePatch.setFontSize(sliderSize.roundToInt().toFloat()))
                                openSheet = null
                            },
                        ) {
                            Text("Apply Size")
                        }
                    }
                }
            }

            ToolbarMenu.TEXT_COLOR -> {
                ColorPickerSheetBody(
                    title = "Text Color",
                    palette = palette,
                    swatches = TEXT_COLOR_SWATCHES,
                    activeHex = activeStyle.color,
                    defaultFallbackHex = "#3b82f6",
                    onPick = { hex ->
                        onApplyPatch(StylePatch.setColor(hex))
                        openSheet = null
                    },
                    onLivePick = { hex ->
                        onApplyPatch(StylePatch(color = hex))
                    },
                    onClose = { openSheet = null },
                )
            }

            ToolbarMenu.HIGHLIGHT -> {
                ColorPickerSheetBody(
                    title = "Text Highlight",
                    palette = palette,
                    swatches = HIGHLIGHT_SWATCHES,
                    activeHex = activeStyle.backgroundColor,
                    defaultFallbackHex = "#fef08a",
                    onPick = { hex ->
                        onApplyPatch(StylePatch.setBackgroundColor(hex))
                        openSheet = null
                    },
                    onLivePick = { hex ->
                        onApplyPatch(StylePatch(backgroundColor = hex))
                    },
                    onClose = { openSheet = null },
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColorPickerSheetBody(
    title: String,
    palette: FolioPalette,
    swatches: List<Pair<String, String?>>,
    activeHex: String?,
    defaultFallbackHex: String,
    onPick: (String?) -> Unit,
    onLivePick: (String) -> Unit,
    onClose: () -> Unit,
) {
    val initialHsv = remember(activeHex) {
        (activeHex?.let(::hexToHsv) ?: hexToHsv(defaultFallbackHex)) ?: HsvColor(210f, 0.75f, 0.96f)
    }
    var hsv by remember(activeHex) { mutableStateOf(initialHsv) }
    var hexText by remember(activeHex) { mutableStateOf(hsvToHex(initialHsv)) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .navigationBarsPadding()
            .padding(horizontal = 20.dp)
            .padding(bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(20.dp)
                        .clip(CircleShape)
                        .background(Color(hsvToRgbInt(hsv)))
                        .border(1.dp, palette.borderSubtle, CircleShape),
                )
                Text(
                    text = hexText,
                    style = MaterialTheme.typography.labelMedium,
                    color = palette.textSecondary,
                )
                TextButton(onClick = onClose) {
                    Text("Done")
                }
            }
        }
        SwatchFlowGrid(
            palette = palette,
            swatches = swatches,
            activeHex = activeHex,
            onPick = onPick,
        )
        HorizontalDivider(color = palette.borderHairline)
        Text(
            text = "Color Range Circle",
            style = MaterialTheme.typography.labelMedium,
            color = palette.textSecondary,
        )
        Box(
            modifier = Modifier.fillMaxWidth(),
            contentAlignment = Alignment.Center,
        ) {
            ColorRangeWheel(
                hsv = hsv,
                palette = palette,
                onHsvChange = { updated ->
                    hsv = updated
                    hexText = hsvToHex(updated)
                },
                onCommit = { updated ->
                    onLivePick(hsvToHex(updated))
                },
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "Brightness",
                style = MaterialTheme.typography.labelSmall,
                color = palette.textSecondary,
            )
            Slider(
                value = hsv.value,
                onValueChange = { v ->
                    val updated = hsv.copy(value = v.coerceIn(0f, 1f))
                    hsv = updated
                    hexText = hsvToHex(updated)
                },
                onValueChangeFinished = {
                    onLivePick(hsvToHex(hsv))
                },
                valueRange = 0f..1f,
                modifier = Modifier.weight(1f),
                colors = SliderDefaults.colors(
                    thumbColor = palette.accentPrimary,
                    activeTrackColor = palette.accentPrimary,
                    inactiveTrackColor = palette.borderSubtle,
                ),
            )
        }
        HexApplyRow(
            palette = palette,
            hexText = hexText,
            onHexTextChange = { hexText = it },
            onApply = { normalized ->
                hexToHsv(normalized)?.let { hsv = it }
                hexText = normalized
                onLivePick(normalized)
            },
        )
    }
}

@Composable
private fun ColorRangeWheel(
    hsv: HsvColor,
    palette: FolioPalette,
    onHsvChange: (HsvColor) -> Unit,
    onCommit: (HsvColor) -> Unit,
) {
    val hueColors = remember {
        listOf(
            Color(0xFFFF0000),
            Color(0xFFFFFF00),
            Color(0xFF00FF00),
            Color(0xFF00FFFF),
            Color(0xFF0000FF),
            Color(0xFFFF00FF),
            Color(0xFFFF0000),
        )
    }
    var latestHsv by remember(hsv) { mutableStateOf(hsv) }

    fun updateFromOffset(pos: Offset, widthPx: Float, heightPx: Float): HsvColor {
        val cx = widthPx * 0.5f
        val cy = heightPx * 0.5f
        val radius = (min(widthPx, heightPx) * 0.5f).coerceAtLeast(1f)
        val (h, s) = wheelOffsetToHueSat(pos.x - cx, pos.y - cy, radius)
        val v = if (latestHsv.value < 0.05f) 1f else latestHsv.value
        val updated = HsvColor(h, s, v)
        latestHsv = updated
        onHsvChange(updated)
        return updated
    }

    Canvas(
        modifier = Modifier
            .size(184.dp)
            .clip(CircleShape)
            .pointerInput(Unit) {
                detectTapGestures { offset ->
                    val updated = updateFromOffset(offset, size.width.toFloat(), size.height.toFloat())
                    onCommit(updated)
                }
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = { offset ->
                        updateFromOffset(offset, size.width.toFloat(), size.height.toFloat())
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        updateFromOffset(change.position, size.width.toFloat(), size.height.toFloat())
                    },
                    onDragEnd = {
                        onCommit(latestHsv)
                    },
                )
            },
    ) {
        val radius = size.minDimension * 0.5f
        val center = Offset(size.width * 0.5f, size.height * 0.5f)
        drawCircle(
            brush = Brush.sweepGradient(hueColors, center = center),
            radius = radius,
            center = center,
        )
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(Color.White, Color.Transparent),
                center = center,
                radius = radius,
            ),
            radius = radius,
            center = center,
        )
        if (hsv.value < 1f) {
            drawCircle(
                color = Color.Black.copy(alpha = (1f - hsv.value).coerceIn(0f, 1f)),
                radius = radius,
                center = center,
            )
        }
        drawCircle(
            color = palette.borderSubtle,
            radius = radius,
            center = center,
            style = Stroke(width = 1.5.dp.toPx()),
        )
        val (dx, dy) = hueSatToWheelOffset(hsv.hueDeg, hsv.saturation, (radius - 6.dp.toPx()).coerceAtLeast(1f))
        val selectorCenter = Offset(center.x + dx, center.y + dy)
        val selectedColor = Color(hsvToRgbInt(hsv))
        drawCircle(
            color = selectedColor,
            radius = 8.dp.toPx(),
            center = selectorCenter,
        )
        drawCircle(
            color = if (hsv.value > 0.55f) Color(0xFF111827) else Color.White,
            radius = 8.dp.toPx(),
            center = selectorCenter,
            style = Stroke(width = 2.dp.toPx()),
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SwatchFlowGrid(
    palette: FolioPalette,
    swatches: List<Pair<String, String?>>,
    activeHex: String?,
    onPick: (String?) -> Unit,
) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        swatches.forEach { (label, hex) ->
            val color = parseHexColor(hex) ?: palette.bgCard
            val active = activeHex == hex
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .background(color)
                    .border(
                        width = if (active) 3.dp else 1.dp,
                        color = if (active) palette.accentPrimary else palette.borderSubtle,
                        shape = CircleShape,
                    )
                    .clickable { onPick(hex) },
                contentAlignment = Alignment.Center,
            ) {
                if (hex == null) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = label,
                        tint = palette.textPrimary,
                        modifier = Modifier.size(18.dp),
                    )
                } else if (active) {
                    Icon(
                        imageVector = Icons.Rounded.Check,
                        contentDescription = label,
                        tint = Color.White,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun HexApplyRow(
    palette: FolioPalette,
    hexText: String,
    onHexTextChange: (String) -> Unit,
    onApply: (String) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OutlinedTextField(
            value = hexText,
            onValueChange = onHexTextChange,
            singleLine = true,
            label = { Text("Custom #RRGGBB") },
            shape = FolioShapes.SmallShape,
            modifier = Modifier.weight(1f),
        )
        Button(
            onClick = {
                val parsed = parseHexColor(hexText)
                if (parsed != null) {
                    val normalized = "#" + hexText.trim().removePrefix("#").lowercase()
                    onApply(normalized)
                }
            },
        ) {
            Text("Apply")
        }
    }
}

@Composable
private fun PillChip(
    palette: FolioPalette,
    label: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = CircleShape,
        color = if (active) palette.accentSoft else palette.bgCard,
        border = BorderStroke(
            width = 1.dp,
            color = if (active) palette.accentPrimary else palette.borderHairline,
        ),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.Medium,
            color = if (active) palette.accentPrimary else palette.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier
                .widthIn(max = 120.dp)
                .padding(horizontal = 12.dp, vertical = 7.dp),
        )
    }
}

@Composable
private fun PillIconChip(
    palette: FolioPalette,
    icon: ImageVector,
    contentDescription: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = CircleShape,
        color = if (active) palette.accentSoft else palette.bgCard,
        border = BorderStroke(
            width = 1.dp,
            color = if (active) palette.accentPrimary else palette.borderHairline,
        ),
    ) {
        Box(
            modifier = Modifier.size(34.dp),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = contentDescription,
                tint = if (active) palette.accentPrimary else palette.textPrimary,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}
