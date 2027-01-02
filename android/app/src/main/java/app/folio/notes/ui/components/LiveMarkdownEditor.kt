package app.folio.notes.ui.components

import android.graphics.BitmapFactory
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.rich.BlockGroup
import app.folio.notes.rich.LiveCursorState
import app.folio.notes.rich.MEMORY_MAX_HEIGHT
import app.folio.notes.rich.MEMORY_MIN_HEIGHT
import app.folio.notes.rich.MEMORY_MIN_WIDTH
import app.folio.notes.rich.MemoryResizeHandle
import app.folio.notes.rich.RichBlockView
import app.folio.notes.rich.canSideBySideSquareWrap
import app.folio.notes.rich.computeMemoryResize
import app.folio.notes.rich.dragXPercent
import app.folio.notes.rich.groupBlocksForWrap
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.fontFamilyForName
import app.folio.notes.ui.theme.headingBoost
import app.folio.notes.ui.theme.toStyledAnnotatedString
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.folio_ffi.FolioCalloutKind
import uniffi.folio_ffi.FolioImageAlign
import uniffi.folio_ffi.FolioImageWrap
import uniffi.folio_ffi.FolioLiveEnhancements
import uniffi.folio_ffi.FolioTableAlign
import kotlin.math.roundToInt

/**
 * Live Block Markdown view (ADR 0010): rich styled text blocks with hidden inline
 * span tags and Memory image blocks with Break or Square text wrapping.
 */
@Composable
fun LiveMarkdownEditor(
    palette: FolioPalette,
    rawText: String,
    blocks: List<RichBlockView>,
    liveCursor: LiveCursorState?,
    defaultFontSize: Float,
    defaultFontFamily: String,
    notePath: String?,
    placeholder: String,
    modifier: Modifier = Modifier,
    onBlockValueChange: (RichBlockView, TextFieldValue) -> Unit,
    onImageClick: (RichBlockView) -> Unit,
    onImageDragX: (RichBlockView, Int) -> Unit,
    onImageResize: (RichBlockView, Int, Int?) -> Unit,
    onImageRemove: (RichBlockView) -> Unit,
    resolveAssetPath: (String) -> String?,
    enhancements: FolioLiveEnhancements = FolioLiveEnhancements(emptyList(), emptyList()),
    onToggleChecklist: (Int) -> Unit = {},
) {
    val blockSpans = remember(blocks, enhancements) {
        blocks.map { blk ->
            val hasTableOrCode = !blk.isImage && (
                enhancements.tables.any { it.startUtf16.toInt() in blk.startUtf16..blk.endUtf16 } ||
                    enhancements.codeBlocks.any { it.startUtf16.toInt() in blk.startUtf16..blk.endUtf16 }
                )
            blk.toBlockSpan().copy(hasTableOrCode = hasTableOrCode)
        }
    }
    val groups = remember(blockSpans) { groupBlocksForWrap(blockSpans) }

    BoxWithConstraints(
        modifier = modifier
            .fillMaxSize()
            .background(palette.bgCanvas),
    ) {
        val containerWidth = maxWidth
        val containerWidthPx = with(LocalDensity.current) { (containerWidth - 32.dp).coerceAtLeast(0.dp).toPx() }
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (blocks.isEmpty()) {
                Text(
                    text = placeholder,
                    color = palette.textMuted,
                    fontSize = defaultFontSize.sp,
                )
            }
            groups.forEach { group ->
                when (group) {
                    is BlockGroup.Single -> {
                        val block = blocks.getOrNull(group.index) ?: return@forEach
                        if (block.isImage) {
                            val maxImgDp = (containerWidth - 32.dp).coerceAtLeast(120.dp)
                            val imgWidthDp = when (block.align) {
                                FolioImageAlign.FULL -> maxImgDp
                                else -> (block.width?.dp ?: 280.dp).coerceIn(120.dp, maxImgDp)
                            }
                            val imgWidthPx = with(LocalDensity.current) { imgWidthDp.toPx() }
                            val freePx = (containerWidthPx - imgWidthPx).coerceAtLeast(0f)
                            val alignment = when {
                                block.wrap == FolioImageWrap.SQUARE -> Alignment.TopStart
                                block.align == FolioImageAlign.LEFT -> Alignment.TopStart
                                else -> Alignment.TopCenter
                            }
                            val xOffsetPx = if (block.wrap == FolioImageWrap.SQUARE && block.align != FolioImageAlign.FULL) {
                                (freePx * block.xPercent.coerceIn(0, 100) / 100f).roundToInt()
                            } else {
                                0
                            }
                            Box(
                                modifier = Modifier.fillMaxWidth(),
                                contentAlignment = alignment,
                            ) {
                                ImageBlockCard(
                                    block = block,
                                    palette = palette,
                                    notePath = notePath,
                                    widthDp = imgWidthDp,
                                    maxWidthDp = maxImgDp,
                                    freeWidthPx = freePx,
                                    resolveAssetPath = resolveAssetPath,
                                    onClick = { onImageClick(block) },
                                    onDragXCommit = { xPct -> onImageDragX(block, xPct) },
                                    onResizeCommit = { nextW, nextH -> onImageResize(block, nextW, nextH) },
                                    onRemove = { onImageRemove(block) },
                                    modifier = Modifier.offset { IntOffset(xOffsetPx, 0) },
                                )
                            }
                        } else {
                            LiveTextBlock(
                                block = block,
                                palette = palette,
                                rawText = rawText,
                                liveCursor = liveCursor,
                                defaultFontSize = defaultFontSize,
                                defaultFontFamily = defaultFontFamily,
                                placeholder = placeholder,
                                enhancements = enhancements,
                                onToggleChecklist = onToggleChecklist,
                                onValueChange = { onBlockValueChange(block, it) },
                            )
                        }
                    }

                    is BlockGroup.SquareWrap -> {
                        val imageBlock = blocks.getOrNull(group.imageIndex)
                        val textBlock = blocks.getOrNull(group.textIndex)
                        if (imageBlock != null && textBlock != null) {
                            val innerWidth = (containerWidth - 32.dp).coerceAtLeast(120.dp)
                            val maxSquareWidth = (innerWidth * 0.6f).coerceAtLeast(120.dp)
                            val imageWidth = (imageBlock.width?.dp ?: (innerWidth * 0.45f))
                                .coerceIn(120.dp, maxSquareWidth)
                            val freePx = with(LocalDensity.current) {
                                (innerWidth - imageWidth).coerceAtLeast(0.dp).toPx()
                            }
                            if (!canSideBySideSquareWrap(innerWidth.value, imageWidth.value)) {
                                Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                                    ImageBlockCard(
                                        block = imageBlock,
                                        palette = palette,
                                        notePath = notePath,
                                        widthDp = (imageBlock.width?.dp ?: 280.dp).coerceIn(120.dp, innerWidth),
                                        maxWidthDp = innerWidth,
                                        freeWidthPx = freePx,
                                        resolveAssetPath = resolveAssetPath,
                                        onClick = { onImageClick(imageBlock) },
                                        onDragXCommit = { xPct -> onImageDragX(imageBlock, xPct) },
                                        onResizeCommit = { nextW, nextH -> onImageResize(imageBlock, nextW, nextH) },
                                        onRemove = { onImageRemove(imageBlock) },
                                    )
                                }
                                LiveTextBlock(
                                    block = textBlock,
                                    palette = palette,
                                    rawText = rawText,
                                    liveCursor = liveCursor,
                                    defaultFontSize = defaultFontSize,
                                    defaultFontFamily = defaultFontFamily,
                                    placeholder = "",
                                    enhancements = enhancements,
                                    onToggleChecklist = onToggleChecklist,
                                    onValueChange = { onBlockValueChange(textBlock, it) },
                                )
                            } else {
                            val imageOnLeft = imageBlock.xPercent < 50
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 4.dp),
                                verticalAlignment = Alignment.Top,
                            ) {
                                if (imageOnLeft) {
                                    ImageBlockCard(
                                        block = imageBlock,
                                        palette = palette,
                                        notePath = notePath,
                                        widthDp = imageWidth,
                                        maxWidthDp = maxSquareWidth,
                                        freeWidthPx = freePx,
                                        resolveAssetPath = resolveAssetPath,
                                        onClick = { onImageClick(imageBlock) },
                                        onDragXCommit = { xPct -> onImageDragX(imageBlock, xPct) },
                                        onResizeCommit = { nextW, nextH -> onImageResize(imageBlock, nextW, nextH) },
                                        onRemove = { onImageRemove(imageBlock) },
                                    )
                                    Spacer(Modifier.width(10.dp))
                                    Column(Modifier.weight(1f)) {
                                        LiveTextBlock(
                                            block = textBlock,
                                            palette = palette,
                                            rawText = rawText,
                                            liveCursor = liveCursor,
                                            defaultFontSize = defaultFontSize,
                                            defaultFontFamily = defaultFontFamily,
                                            placeholder = "",
                                            enhancements = enhancements,
                                            onToggleChecklist = onToggleChecklist,
                                            onValueChange = { onBlockValueChange(textBlock, it) },
                                        )
                                    }
                                } else {
                                    Column(Modifier.weight(1f)) {
                                        LiveTextBlock(
                                            block = textBlock,
                                            palette = palette,
                                            rawText = rawText,
                                            liveCursor = liveCursor,
                                            defaultFontSize = defaultFontSize,
                                            defaultFontFamily = defaultFontFamily,
                                            placeholder = "",
                                            enhancements = enhancements,
                                            onToggleChecklist = onToggleChecklist,
                                            onValueChange = { onBlockValueChange(textBlock, it) },
                                        )
                                    }
                                    Spacer(Modifier.width(10.dp))
                                    ImageBlockCard(
                                        block = imageBlock,
                                        palette = palette,
                                        notePath = notePath,
                                        widthDp = imageWidth,
                                        maxWidthDp = maxSquareWidth,
                                        freeWidthPx = freePx,
                                        resolveAssetPath = resolveAssetPath,
                                        onClick = { onImageClick(imageBlock) },
                                        onDragXCommit = { xPct -> onImageDragX(imageBlock, xPct) },
                                        onResizeCommit = { nextW, nextH -> onImageResize(imageBlock, nextW, nextH) },
                                        onRemove = { onImageRemove(imageBlock) },
                                    )
                                }
                            }
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LiveTextBlock(
    block: RichBlockView,
    palette: FolioPalette,
    rawText: String,
    liveCursor: LiveCursorState?,
    defaultFontSize: Float,
    defaultFontFamily: String,
    placeholder: String,
    enhancements: FolioLiveEnhancements,
    onToggleChecklist: (Int) -> Unit,
    onValueChange: (TextFieldValue) -> Unit,
) {
    val transform = remember(block.startUtf16, block.endUtf16, rawText) {
        block.liveTransform(rawText)
    }
    val visible = transform.visibleText
    val maxLineSp = remember(block, defaultFontSize) {
        block.lines.maxOfOrNull { line ->
            val baseLine = defaultFontSize + headingBoost(line.headingLevel)
            line.runs.maxOfOrNull { it.style.fontSize ?: baseLine } ?: baseLine
        } ?: defaultFontSize
    }
    val baseTextStyle = remember(defaultFontSize, maxLineSp, defaultFontFamily, palette) {
        TextStyle(
            color = palette.textPrimary,
            fontFamily = fontFamilyForName(defaultFontFamily),
            fontSize = defaultFontSize.sp,
            lineHeight = (maxOf(defaultFontSize, maxLineSp) * 1.5f).sp,
        )
    }
    val visual = remember(block, palette, defaultFontSize, defaultFontFamily) {
        VisualTransformation { input ->
            val styled = block.toStyledAnnotatedString(palette, defaultFontSize, defaultFontFamily)
            val out = if (styled.text == input.text) {
                styled
            } else {
                buildAnnotatedString { append(input.text) }
            }
            TransformedText(out, OffsetMapping.Identity)
        }
    }
    val selection = if (liveCursor?.blockStartUtf16 == block.startUtf16) {
        TextRange(
            liveCursor.selectionStart.coerceIn(0, visible.length),
            liveCursor.selectionEnd.coerceIn(0, visible.length),
        )
    } else {
        TextRange.Zero
    }
    val value = TextFieldValue(visible, selection)

    val callout = remember(block) { block.lines.firstNotNullOfOrNull { it.calloutKind } }
    val checklistLines = remember(block) { block.lines.filter { it.checklistChecked != null } }
    val blockCodeBlocks = remember(enhancements, block) {
        enhancements.codeBlocks.filter {
            it.startUtf16.toInt() >= block.startUtf16 && it.startUtf16.toInt() <= block.endUtf16
        }
    }
    val blockTables = remember(enhancements, block) {
        enhancements.tables.filter {
            it.startUtf16.toInt() >= block.startUtf16 && it.startUtf16.toInt() <= block.endUtf16
        }
    }
    val clipboard = LocalClipboardManager.current

    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (callout != null) {
            val accent = when (callout) {
                FolioCalloutKind.NOTE -> Color(0xFF3B82F6)
                FolioCalloutKind.TIP -> Color(0xFF22C55E)
                FolioCalloutKind.IMPORTANT -> Color(0xFFA855F7)
                FolioCalloutKind.WARNING -> Color(0xFFF97316)
                FolioCalloutKind.CAUTION -> Color(0xFFEF4444)
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(accent.copy(alpha = 0.12f))
                    .border(1.dp, accent.copy(alpha = 0.35f), RoundedCornerShape(8.dp))
                    .padding(horizontal = 10.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = callout.name,
                    color = accent,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.Bold,
                )
            }
        }

        if (checklistLines.isNotEmpty()) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                checklistLines.forEach { line ->
                    val checked = line.checklistChecked == true
                    val label = line.runs.joinToString("") { it.text }.trim().ifEmpty { line.rawText.trim() }
                    FilterChip(
                        selected = checked,
                        onClick = { onToggleChecklist(line.rawStartUtf16) },
                        label = {
                            Text(
                                text = "${if (checked) "☑" else "☐"} $label",
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = palette.bgTabActive,
                            selectedLabelColor = palette.accentPrimary,
                        ),
                    )
                }
            }
        }

        blockCodeBlocks.forEach { cb ->
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(8.dp),
                color = palette.bgChrome,
                border = BorderStroke(1.dp, palette.borderHairline),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = cb.language ?: "code",
                        color = palette.textMuted,
                        style = MaterialTheme.typography.labelSmall,
                    )
                    TextButton(onClick = { clipboard.setText(AnnotatedString(cb.codeText)) }) {
                        Text("Copy", color = palette.accentPrimary)
                    }
                }
            }
        }

        blockTables.forEach { tbl ->
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(10.dp),
                color = palette.bgChrome,
                border = BorderStroke(1.dp, palette.borderHairline),
            ) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(palette.bgTabActive)
                            .padding(horizontal = 8.dp, vertical = 6.dp),
                    ) {
                        tbl.headers.forEachIndexed { idx, h ->
                            val align = when (tbl.alignments.getOrNull(idx)) {
                                FolioTableAlign.CENTER -> TextAlign.Center
                                FolioTableAlign.RIGHT -> TextAlign.End
                                else -> TextAlign.Start
                            }
                            Text(
                                text = h,
                                color = palette.textPrimary,
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.SemiBold,
                                textAlign = align,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                    tbl.rows.forEach { row ->
                        HorizontalDivider(color = palette.borderHairline)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 8.dp, vertical = 5.dp),
                        ) {
                            row.cells.forEachIndexed { idx, cell ->
                                val align = when (tbl.alignments.getOrNull(idx)) {
                                    FolioTableAlign.CENTER -> TextAlign.Center
                                    FolioTableAlign.RIGHT -> TextAlign.End
                                    else -> TextAlign.Start
                                }
                                Text(
                                    text = cell,
                                    color = palette.textSecondary,
                                    style = MaterialTheme.typography.labelSmall,
                                    textAlign = align,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }
                }
            }
        }

        Box(modifier = Modifier.fillMaxWidth()) {
            if (visible.isEmpty() && placeholder.isNotEmpty()) {
                Text(
                    text = placeholder,
                    color = palette.textMuted,
                    style = baseTextStyle,
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                textStyle = baseTextStyle,
                cursorBrush = SolidColor(palette.accentPrimary),
                visualTransformation = visual,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun ImageBlockCard(
    block: RichBlockView,
    palette: FolioPalette,
    notePath: String?,
    widthDp: androidx.compose.ui.unit.Dp,
    maxWidthDp: androidx.compose.ui.unit.Dp,
    freeWidthPx: Float,
    resolveAssetPath: (String) -> String?,
    onClick: () -> Unit,
    onDragXCommit: (Int) -> Unit,
    onResizeCommit: (Int, Int?) -> Unit,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var bitmap by remember(block.src, notePath) { mutableStateOf<androidx.compose.ui.graphics.ImageBitmap?>(null) }
    var failed by remember(block.src, notePath) { mutableStateOf(false) }
    var dragDeltaPx by remember(block.startUtf16, block.xPercent) { mutableFloatStateOf(0f) }
    var previewWidthDp by remember(block.startUtf16, block.width, block.height, widthDp) {
        mutableStateOf<Float?>(null)
    }
    var previewHeightDp by remember(block.startUtf16, block.width, block.height, widthDp) {
        mutableStateOf<Float?>(null)
    }
    val density = LocalDensity.current
    val effectiveMaxDp = maxWidthDp.value.coerceAtLeast(MEMORY_MIN_WIDTH)
    val baseWidthDp = widthDp.value.coerceIn(MEMORY_MIN_WIDTH, effectiveMaxDp)
    val baseHeightDp = (
        block.height?.toFloat()
            ?: bitmap?.let { b -> baseWidthDp * (b.height.toFloat() / b.width.coerceAtLeast(1).toFloat()) }
            ?: (baseWidthDp * 0.72f)
        ).coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT)
    val activeWidthDp = (previewWidthDp ?: baseWidthDp).dp
    val explicitHeightDp = if (previewWidthDp != null || previewHeightDp != null) {
        previewHeightDp
    } else {
        block.height?.toFloat()
    }

    LaunchedEffect(block.src, notePath) {
        val src = block.src
        if (src.isNullOrBlank()) {
            bitmap = null
            failed = true
            return@LaunchedEffect
        }
        val resolved = resolveAssetPath(src)
        val decoded = withContext(Dispatchers.IO) {
            resolved?.let { path ->
                runCatching { BitmapFactory.decodeFile(path) }.getOrNull()
            }
        }
        bitmap = decoded?.asImageBitmap()
        failed = decoded == null
    }

    Box(
        modifier = modifier
            .width(activeWidthDp)
            .offset { IntOffset(dragDeltaPx.roundToInt(), 0) }
            .clip(RoundedCornerShape(10.dp))
            .background(palette.bgChrome)
            .border(1.dp, palette.borderHairline, RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .pointerInput(block.startUtf16, block.xPercent, freeWidthPx) {
                detectHorizontalDragGestures(
                    onHorizontalDrag = { change, dragAmount ->
                        change.consume()
                        dragDeltaPx += dragAmount
                    },
                    onDragEnd = {
                        val nextX = dragXPercent(block.xPercent, dragDeltaPx, freeWidthPx)
                        dragDeltaPx = 0f
                        onDragXCommit(nextX)
                    },
                    onDragCancel = { dragDeltaPx = 0f },
                )
            },
    ) {
        val current = bitmap
        if (current != null) {
            val imageMod = Modifier
                .fillMaxWidth()
                .let { mod ->
                    if (explicitHeightDp != null) {
                        mod.height(explicitHeightDp.coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT).dp)
                    } else {
                        mod
                    }
                }
                .clip(RoundedCornerShape(9.dp))
            Image(
                bitmap = current,
                contentDescription = block.alt,
                modifier = imageMod,
                contentScale = if (explicitHeightDp != null) ContentScale.FillBounds else ContentScale.FillWidth,
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height((explicitHeightDp ?: 88f).coerceIn(MEMORY_MIN_HEIGHT, MEMORY_MAX_HEIGHT).dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = if (failed) {
                        "Image not found: ${block.alt.ifEmpty { block.src.orEmpty() }}"
                    } else {
                        "Loading image…"
                    },
                    color = palette.textMuted,
                    style = MaterialTheme.typography.labelSmall,
                )
            }
        }

        // Invisible 8-perimeter edge & corner hit targets (vertical, horizontal, diagonal).
        MemoryResizeHandle.entries.forEach { handle ->
            MemoryResizeHandleTarget(
                handle = handle,
                blockKey = block.startUtf16,
                baseWidthDp = baseWidthDp,
                baseHeightDp = baseHeightDp,
                hasCustomHeight = block.height != null,
                effectiveMaxDp = effectiveMaxDp,
                density = density,
                onPreview = { w, h ->
                    previewWidthDp = w.toFloat()
                    previewHeightDp = h?.toFloat()
                },
                onCommit = { w, h ->
                    previewWidthDp = null
                    previewHeightDp = null
                    onResizeCommit(w, h)
                },
                onCancel = {
                    previewWidthDp = null
                    previewHeightDp = null
                },
            )
        }

        // Single corner close ('×') button.
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(6.dp)
                .size(24.dp)
                .clip(CircleShape)
                .background(palette.bgCanvas.copy(alpha = 0.78f))
                .border(1.dp, palette.borderHairline, CircleShape)
                .clickable(onClick = onRemove),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = "×",
                color = palette.textPrimary,
                style = MaterialTheme.typography.labelMedium,
            )
        }
    }
}

@Composable
private fun BoxScope.MemoryResizeHandleTarget(
    handle: MemoryResizeHandle,
    blockKey: Int,
    baseWidthDp: Float,
    baseHeightDp: Float,
    hasCustomHeight: Boolean,
    effectiveMaxDp: Float,
    density: androidx.compose.ui.unit.Density,
    onPreview: (Int, Int?) -> Unit,
    onCommit: (Int, Int?) -> Unit,
    onCancel: () -> Unit,
) {
    val positioned = when (handle) {
        MemoryResizeHandle.TOP -> Modifier
            .align(Alignment.TopCenter)
            .fillMaxWidth()
            .padding(horizontal = 22.dp)
            .height(18.dp)
        MemoryResizeHandle.BOTTOM -> Modifier
            .align(Alignment.BottomCenter)
            .fillMaxWidth()
            .padding(horizontal = 22.dp)
            .height(18.dp)
        MemoryResizeHandle.LEFT -> Modifier
            .align(Alignment.CenterStart)
            .width(18.dp)
            .padding(vertical = 22.dp)
            .height((baseHeightDp - 44f).coerceAtLeast(24f).dp)
        MemoryResizeHandle.RIGHT -> Modifier
            .align(Alignment.CenterEnd)
            .width(18.dp)
            .padding(vertical = 22.dp)
            .height((baseHeightDp - 44f).coerceAtLeast(24f).dp)
        MemoryResizeHandle.TOP_LEFT -> Modifier.align(Alignment.TopStart).size(22.dp)
        MemoryResizeHandle.TOP_RIGHT -> Modifier.align(Alignment.TopEnd).size(22.dp)
        MemoryResizeHandle.BOTTOM_LEFT -> Modifier.align(Alignment.BottomStart).size(22.dp)
        MemoryResizeHandle.BOTTOM_RIGHT -> Modifier.align(Alignment.BottomEnd).size(22.dp)
    }

    Box(
        modifier = positioned
            .pointerInput(blockKey, handle, hasCustomHeight, baseWidthDp) {
                detectTapGestures(
                    onDoubleTap = {
                        if (hasCustomHeight) {
                            onCommit(baseWidthDp.roundToInt(), null)
                        }
                    },
                )
            }
            .pointerInput(blockKey, handle, baseWidthDp, baseHeightDp, hasCustomHeight, effectiveMaxDp) {
                var totalDxDp = 0f
                var totalDyDp = 0f
                detectDragGestures(
                    onDragStart = {
                        totalDxDp = 0f
                        totalDyDp = 0f
                    },
                    onDrag = { change, dragAmount ->
                        change.consume()
                        with(density) {
                            totalDxDp += dragAmount.x.toDp().value
                            totalDyDp += dragAmount.y.toDp().value
                        }
                        val next = computeMemoryResize(
                            handle = handle,
                            startWidth = baseWidthDp,
                            startHeight = baseHeightDp,
                            startHasCustomHeight = hasCustomHeight,
                            dx = totalDxDp,
                            dy = totalDyDp,
                            maxWidth = effectiveMaxDp,
                        )
                        onPreview(next.width, next.height)
                    },
                    onDragEnd = {
                        val finalDims = computeMemoryResize(
                            handle = handle,
                            startWidth = baseWidthDp,
                            startHeight = baseHeightDp,
                            startHasCustomHeight = hasCustomHeight,
                            dx = totalDxDp,
                            dy = totalDyDp,
                            maxWidth = effectiveMaxDp,
                        )
                        totalDxDp = 0f
                        totalDyDp = 0f
                        onCommit(finalDims.width, finalDims.height)
                    },
                    onDragCancel = {
                        totalDxDp = 0f
                        totalDyDp = 0f
                        onCancel()
                    },
                )
            },
    )
}
