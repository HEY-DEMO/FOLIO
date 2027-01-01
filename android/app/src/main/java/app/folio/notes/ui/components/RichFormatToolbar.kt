package app.folio.notes.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.RichStyle
import app.folio.notes.rich.StylePatch
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.parseHexColor

private enum class ToolbarMenu {
    FONT,
    SIZE,
    TEXT_COLOR,
    HIGHLIGHT,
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

private val FONT_SIZES = listOf(10f, 11f, 12f, 14f, 16f, 18f, 20f, 22f, 24f, 28f, 32f, 36f, 40f, 44f, 48f)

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

private val ACCENT_SWATCHES = listOf(
    "Default" to null,
    "Blue" to "#60a5fa",
    "Emerald" to "#34d399",
    "Amber" to "#fbbf24",
    "Pink" to "#f472b6",
    "Violet" to "#c084fc",
)

@Composable
fun RichFormatToolbar(
    palette: FolioPalette,
    activeStyle: RichStyle,
    rawMode: Boolean,
    defaultFontFamily: String,
    defaultFontSize: Float,
    defaultTextColor: String?,
    defaultAccentColor: String?,
    onApplyPatch: (StylePatch) -> Unit,
    onClearStyle: () -> Unit,
    onInsertImage: () -> Unit,
    onToggleRawMode: () -> Unit,
    onSetDefaultFont: (String) -> Unit,
    onSetDefaultSize: (Float) -> Unit,
    onSetDefaultTextColor: (String?) -> Unit,
    onSetDefaultAccentColor: (String?) -> Unit,
) {
    var openMenu by remember { mutableStateOf<ToolbarMenu?>(null) }
    var defaultsOpen by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(palette.bgChrome),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 10.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box {
                ToolbarChip(
                    palette = palette,
                    label = "Font: ${activeStyle.fontFamily ?: defaultFontFamily}",
                    active = openMenu == ToolbarMenu.FONT,
                    onClick = {
                        openMenu = if (openMenu == ToolbarMenu.FONT) null else ToolbarMenu.FONT
                    },
                )
                DropdownMenu(
                    expanded = openMenu == ToolbarMenu.FONT,
                    onDismissRequest = { openMenu = null },
                    modifier = Modifier.width(240.dp),
                ) {
                    var query by remember { mutableStateOf("") }
                    OutlinedTextField(
                        value = query,
                        onValueChange = { query = it },
                        singleLine = true,
                        label = { Text("Search fonts") },
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                    FONT_FAMILIES
                        .filter { query.isBlank() || it.contains(query, ignoreCase = true) }
                        .forEach { family ->
                            DropdownMenuItem(
                                text = { Text(family) },
                                onClick = {
                                    onApplyPatch(StylePatch.setFontFamily(family))
                                    openMenu = null
                                },
                            )
                        }
                }
            }

            Box {
                ToolbarChip(
                    palette = palette,
                    label = "${(activeStyle.fontSize ?: defaultFontSize).toInt()}px",
                    active = openMenu == ToolbarMenu.SIZE,
                    onClick = {
                        openMenu = if (openMenu == ToolbarMenu.SIZE) null else ToolbarMenu.SIZE
                    },
                )
                DropdownMenu(
                    expanded = openMenu == ToolbarMenu.SIZE,
                    onDismissRequest = { openMenu = null },
                    modifier = Modifier.width(180.dp),
                ) {
                    FONT_SIZES.forEach { size ->
                        val active = (activeStyle.fontSize ?: defaultFontSize) == size
                        DropdownMenuItem(
                            text = {
                                Text(
                                    text = "${size.toInt()}px",
                                    color = if (active) palette.accentPrimary else palette.textPrimary,
                                )
                            },
                            onClick = {
                                onApplyPatch(StylePatch.setFontSize(size))
                                openMenu = null
                            },
                        )
                    }
                }
            }

            ToolbarChip(
                palette = palette,
                label = "B",
                active = activeStyle.bold,
                extraStyle = TextStyle(fontWeight = FontWeight.Bold),
                onClick = { onApplyPatch(StylePatch.toggleBold(activeStyle)) },
            )
            ToolbarChip(
                palette = palette,
                label = "I",
                active = activeStyle.italic,
                extraStyle = TextStyle(fontStyle = FontStyle.Italic),
                onClick = { onApplyPatch(StylePatch.toggleItalic(activeStyle)) },
            )
            ToolbarChip(
                palette = palette,
                label = "U",
                active = activeStyle.underline,
                extraStyle = TextStyle(textDecoration = TextDecoration.Underline),
                onClick = { onApplyPatch(StylePatch.toggleUnderline(activeStyle)) },
            )

            Box {
                ToolbarChip(
                    palette = palette,
                    label = "Color",
                    active = openMenu == ToolbarMenu.TEXT_COLOR,
                    onClick = {
                        openMenu = if (openMenu == ToolbarMenu.TEXT_COLOR) null else ToolbarMenu.TEXT_COLOR
                    },
                )
                DropdownMenu(
                    expanded = openMenu == ToolbarMenu.TEXT_COLOR,
                    onDismissRequest = { openMenu = null },
                    modifier = Modifier.width(248.dp),
                ) {
                    SwatchGrid(
                        palette = palette,
                        swatches = TEXT_COLOR_SWATCHES,
                        activeHex = activeStyle.color,
                        onPick = { hex ->
                            onApplyPatch(StylePatch.setColor(hex))
                            openMenu = null
                        },
                    )
                    HexApplyRow(
                        palette = palette,
                        onApply = { hex ->
                            onApplyPatch(StylePatch(color = hex))
                            openMenu = null
                        },
                    )
                }
            }

            Box {
                ToolbarChip(
                    palette = palette,
                    label = "Highlight",
                    active = openMenu == ToolbarMenu.HIGHLIGHT,
                    onClick = {
                        openMenu = if (openMenu == ToolbarMenu.HIGHLIGHT) null else ToolbarMenu.HIGHLIGHT
                    },
                )
                DropdownMenu(
                    expanded = openMenu == ToolbarMenu.HIGHLIGHT,
                    onDismissRequest = { openMenu = null },
                    modifier = Modifier.width(248.dp),
                ) {
                    SwatchGrid(
                        palette = palette,
                        swatches = HIGHLIGHT_SWATCHES,
                        activeHex = activeStyle.backgroundColor,
                        onPick = { hex ->
                            onApplyPatch(StylePatch.setBackgroundColor(hex))
                            openMenu = null
                        },
                    )
                    HexApplyRow(
                        palette = palette,
                        onApply = { hex ->
                            onApplyPatch(StylePatch(backgroundColor = hex))
                            openMenu = null
                        },
                    )
                }
            }

            ToolbarChip(palette, "Clear", false, onClick = onClearStyle)
            ToolbarChip(palette, "+ Image", false, onClick = onInsertImage)
            ToolbarChip(palette, if (rawMode) "Live" else "Raw .md", rawMode, onClick = onToggleRawMode)
            ToolbarChip(palette, "Defaults", false, onClick = { defaultsOpen = true })
        }
        HorizontalDivider(color = palette.borderHairline)
    }

    if (defaultsOpen) {
        AlertDialog(
            onDismissRequest = { defaultsOpen = false },
            title = { Text("Editor Defaults") },
            text = {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text("Default Font", color = palette.textSecondary, fontSize = 11.sp)
                    ChipRow(
                        palette = palette,
                        items = FONT_FAMILIES,
                        activeItem = defaultFontFamily,
                        label = { it },
                        onPick = onSetDefaultFont,
                    )
                    Text("Default Size (px, 10-48)", color = palette.textSecondary, fontSize = 11.sp)
                    ChipRow(
                        palette = palette,
                        items = FONT_SIZES,
                        activeItem = defaultFontSize,
                        label = { it.toInt().toString() },
                        onPick = onSetDefaultSize,
                    )
                    Text("Default Text Color", color = palette.textSecondary, fontSize = 11.sp)
                    SwatchGrid(
                        palette = palette,
                        swatches = TEXT_COLOR_SWATCHES,
                        activeHex = defaultTextColor,
                        onPick = onSetDefaultTextColor,
                    )
                    Text("Accent Color", color = palette.textSecondary, fontSize = 11.sp)
                    SwatchGrid(
                        palette = palette,
                        swatches = ACCENT_SWATCHES,
                        activeHex = defaultAccentColor,
                        onPick = onSetDefaultAccentColor,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { defaultsOpen = false }) { Text("Done") }
            },
        )
    }
}

@Composable
private fun <T> ChipRow(
    palette: FolioPalette,
    items: List<T>,
    activeItem: T,
    label: (T) -> String,
    onPick: (T) -> Unit,
) {
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        items.forEach { item ->
            val active = item == activeItem
            Text(
                text = label(item),
                color = if (active) palette.accentPrimary else palette.textPrimary,
                fontSize = 11.sp,
                modifier = Modifier
                    .clip(RoundedCornerShape(5.dp))
                    .background(if (active) palette.bgTabActive else palette.bgCanvas)
                    .border(
                        1.dp,
                        if (active) palette.accentPrimary else palette.borderHairline,
                        RoundedCornerShape(5.dp),
                    )
                    .clickable { onPick(item) }
                    .padding(horizontal = 7.dp, vertical = 4.dp),
            )
        }
    }
}

@Composable
private fun SwatchGrid(
    palette: FolioPalette,
    swatches: List<Pair<String, String?>>,
    activeHex: String?,
    onPick: (String?) -> Unit,
) {
    Column(
        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        swatches.chunked(6).forEach { rowItems ->
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                rowItems.forEach { (label, hex) ->
                    val color = parseHexColor(hex) ?: palette.textPrimary
                    val active = activeHex == hex
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(color)
                            .border(
                                width = if (active) 2.dp else 1.dp,
                                color = if (active) palette.accentPrimary else palette.borderHairline,
                                shape = RoundedCornerShape(6.dp),
                            )
                            .clickable { onPick(hex) },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (hex == null) {
                            Text(
                                text = "×",
                                color = Color.White.copy(alpha = 0.85f),
                                fontSize = 13.sp,
                            )
                        }
                    }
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
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        OutlinedTextField(
            value = hexText,
            onValueChange = { hexText = it },
            singleLine = true,
            label = { Text("#RRGGBB") },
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
            Text("Apply", fontSize = 11.sp)
        }
    }
}

@Composable
private fun ToolbarChip(
    palette: FolioPalette,
    label: String,
    active: Boolean,
    onClick: () -> Unit,
    extraStyle: TextStyle = TextStyle.Default,
) {
    Text(
        text = label,
        style = TextStyle(
            color = if (active) palette.accentPrimary else palette.textPrimary,
            fontSize = 12.sp,
        ).merge(extraStyle),
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (active) palette.bgTabActive else palette.bgCanvas)
            .border(
                1.dp,
                if (active) palette.accentPrimary else palette.borderHairline,
                RoundedCornerShape(6.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
    )
}
