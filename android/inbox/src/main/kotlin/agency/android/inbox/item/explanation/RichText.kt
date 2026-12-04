package agency.android.inbox.item.explanation

import java.net.URI
import androidx.compose.foundation.text.ClickableText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.material3.MaterialTheme

private val markdownLink = Regex("\\[([^\\]]+)]\\((https?://[^\\s)]+)\\)")
private val rawLink = Regex("https?://[^\\s<>()]+")

internal fun explanationText(text: String): AnnotatedString = buildAnnotatedString {
    var cursor = 0
    while (cursor < text.length) {
        val markdown = markdownLink.find(text, cursor)
        val raw = rawLink.find(text, cursor)
        val next = listOfNotNull(markdown, raw).minByOrNull { it.range.first }
        if (next == null) { append(text.substring(cursor)); break }
        if (next.range.first > cursor) append(text.substring(cursor, next.range.first))
        val target: String
        val label: String
        val end: Int
        if (markdown != null && next.range == markdown.range) {
            label = markdown.groupValues[1]; target = markdown.groupValues[2]; end = markdown.range.last + 1
        } else {
            val rawMatch = raw ?: error("raw link missing")
            target = rawMatch.value.trimEnd('.', ',', ';', ':', '!', '?'); label = target; end = next.range.first + target.length
        }
        val host = runCatching { URI(target).host }.getOrNull()
        if (host.isNullOrBlank()) { append(text.substring(next.range.first, end)); cursor = end; continue }
        pushStringAnnotation("explanation-url", target)
        withStyle(SpanStyle(fontWeight = FontWeight.Medium, textDecoration = TextDecoration.Underline)) {
            append(label)
            if (label != target) append(" ($host)")
        }
        pop()
        cursor = end
    }
}

@Composable
internal fun ExplanationText(text: String, modifier: Modifier = Modifier, style: androidx.compose.ui.text.TextStyle = androidx.compose.ui.text.TextStyle.Default) {
    val uriHandler = LocalUriHandler.current
    val annotated = explanationText(text)
    SelectionContainer {
        ClickableText(annotated, modifier = modifier, style = style, onClick = { offset ->
            annotated.getStringAnnotations("explanation-url", offset, offset).firstOrNull()?.let { uriHandler.openUri(it.item) }
        })
    }
}
