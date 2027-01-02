package app.folio.notes.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.RichStyle
import app.folio.notes.rich.StylePatch
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.FolioShapes
import app.folio.notes.ui.theme.parseHexColor
import kotlin.math.roundToInt

enum class ToolbarMenu {
    FONT,
    SIZE,
    TEXT_COLOR,
    HIGHLIGHT,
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
                    onPick = { hex ->
                        onApplyPatch(StylePatch.setColor(hex))
                        openSheet = null
                    },
                    onPickCustomHex = { hex ->
                        onApplyPatch(StylePatch(color = hex))
                        openSheet = null
                    },
                )
            }

            ToolbarMenu.HIGHLIGHT -> {
                ColorPickerSheetBody(
                    title = "Text Highlight",
                    palette = palette,
                    swatches = HIGHLIGHT_SWATCHES,
                    activeHex = activeStyle.backgroundColor,
                    onPick = { hex ->
                        onApplyPatch(StylePatch.setBackgroundColor(hex))
                        openSheet = null
                    },
                    onPickCustomHex = { hex ->
                        onApplyPatch(StylePatch(backgroundColor = hex))
                        openSheet = null
                    },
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
    onPick: (String?) -> Unit,
    onPickCustomHex: (String) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp)
            .padding(bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
        )
        SwatchFlowGrid(
            palette = palette,
            swatches = swatches,
            activeHex = activeHex,
            onPick = onPick,
        )
        HexApplyRow(palette = palette, onApply = onPickCustomHex)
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
    onApply: (String) -> Unit,
) {
    var hexText by remember { mutableStateOf("") }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OutlinedTextField(
            value = hexText,
            onValueChange = { hexText = it },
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
                    hexText = ""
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
