package app.folio.notes.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.RichBlockView
import app.folio.notes.ui.theme.FolioPalette
import kotlin.math.roundToInt
import uniffi.folio_ffi.FolioImageAlign
import uniffi.folio_ffi.FolioImageWrap

@Composable
fun MemoryImageSettingsDialog(
    palette: FolioPalette,
    block: RichBlockView,
    onUpdate: (width: Int?, height: Int?, align: FolioImageAlign, xPercent: Int, wrap: FolioImageWrap) -> Unit,
    onDismiss: () -> Unit,
) {
    var xPercent by remember(block.startUtf16) { mutableStateOf(block.xPercent.toFloat()) }
    LaunchedEffect(block.xPercent) {
        xPercent = block.xPercent.toFloat()
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = palette.bgChrome,
        title = { Text("Memory Image", color = palette.textPrimary) },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Width", color = palette.textSecondary, fontSize = 11.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(160 to "Small", 240 to "Medium", 360 to "Large").forEach { (width, label) ->
                        SettingChip(
                            palette = palette,
                            label = label,
                            active = block.align != FolioImageAlign.FULL && block.width == width,
                            onClick = { onUpdate(width, block.height, block.align, block.xPercent, block.wrap) },
                        )
                    }
                    SettingChip(
                        palette = palette,
                        label = "Full",
                        active = block.align == FolioImageAlign.FULL,
                        onClick = { onUpdate(null, block.height, FolioImageAlign.FULL, block.xPercent, block.wrap) },
                    )
                }

                Text(
                    text = block.height?.let { "Height: ${it}dp (Custom)" } ?: "Height: Natural Aspect",
                    color = palette.textSecondary,
                    fontSize = 11.sp,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    SettingChip(
                        palette = palette,
                        label = "Reset Aspect",
                        active = block.height == null,
                        onClick = { onUpdate(block.width, null, block.align, block.xPercent, block.wrap) },
                    )
                }

                Text("Align", color = palette.textSecondary, fontSize = 11.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(
                        FolioImageAlign.LEFT to "Left",
                        FolioImageAlign.CENTER to "Center",
                        FolioImageAlign.FULL to "Full",
                    ).forEach { (align, label) ->
                        SettingChip(
                            palette = palette,
                            label = label,
                            active = block.align == align,
                            onClick = {
                                val nextWidth = if (align == FolioImageAlign.FULL) null else (block.width ?: 280)
                                onUpdate(nextWidth, block.height, align, block.xPercent, block.wrap)
                            },
                        )
                    }
                }

                Text("Horizontal Position: ${xPercent.roundToInt()}%", color = palette.textSecondary, fontSize = 11.sp)
                Slider(
                    value = xPercent,
                    onValueChange = { xPercent = it },
                    onValueChangeFinished = {
                        onUpdate(block.width, block.height, block.align, xPercent.roundToInt().coerceIn(0, 100), block.wrap)
                    },
                    valueRange = 0f..100f,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf(0, 25, 50, 75, 100).forEach { pct ->
                        SettingChip(
                            palette = palette,
                            label = "$pct%",
                            active = block.xPercent == pct,
                            onClick = { onUpdate(block.width, block.height, block.align, pct, block.wrap) },
                        )
                    }
                }

                Text("Text Wrap", color = palette.textSecondary, fontSize = 11.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    SettingChip(
                        palette = palette,
                        label = "Break",
                        active = block.wrap == FolioImageWrap.BREAK,
                        onClick = { onUpdate(block.width, block.height, block.align, block.xPercent, FolioImageWrap.BREAK) },
                    )
                    SettingChip(
                        palette = palette,
                        label = "Square",
                        active = block.wrap == FolioImageWrap.SQUARE,
                        onClick = { onUpdate(block.width, block.height, block.align, block.xPercent, FolioImageWrap.SQUARE) },
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Done") }
        },
    )
}

@Composable
private fun SettingChip(
    palette: FolioPalette,
    label: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    Text(
        text = label,
        color = if (active) palette.accentPrimary else palette.textPrimary,
        fontSize = 12.sp,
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
