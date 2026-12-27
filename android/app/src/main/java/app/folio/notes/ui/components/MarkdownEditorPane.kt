package app.folio.notes.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.folio.notes.ui.theme.FolioPalette
import app.folio.notes.ui.theme.MarkdownVisualTransformation
import uniffi.folio_ffi.FolioHighlightSpan

@Composable
fun MarkdownEditorPane(
    palette: FolioPalette,
    value: TextFieldValue,
    spans: List<FolioHighlightSpan>,
    placeholder: String,
    modifier: Modifier = Modifier,
    onValueChange: (TextFieldValue) -> Unit,
) {
    val lineCount = remember(value.text) {
        maxOf(1, value.text.count { it == '\n' } + 1)
    }
    val visual = remember(spans, palette) {
        MarkdownVisualTransformation(spans, palette)
    }
    val scrollState = rememberScrollState()

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(palette.bgCanvas),
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(scrollState)
                .padding(top = 12.dp, bottom = 32.dp),
        ) {
            Column(
                modifier = Modifier
                    .width(44.dp)
                    .padding(end = 10.dp),
                horizontalAlignment = Alignment.End,
            ) {
                for (ln in 1..lineCount) {
                    Text(
                        text = ln.toString(),
                        color = palette.textMuted,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 13.sp,
                        lineHeight = 24.sp,
                        textAlign = TextAlign.End,
                    )
                }
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .padding(end = 16.dp),
            ) {
                if (value.text.isEmpty()) {
                    Text(
                        text = placeholder,
                        color = palette.textMuted,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 15.sp,
                        lineHeight = 24.sp,
                    )
                }
                BasicTextField(
                    value = value,
                    onValueChange = onValueChange,
                    textStyle = TextStyle(
                        color = palette.textPrimary,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 15.sp,
                        lineHeight = 24.sp,
                    ),
                    cursorBrush = SolidColor(palette.accentPrimary),
                    visualTransformation = visual,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}
