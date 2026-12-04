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
        if (raw != null && next.range == raw.range && isHostOnly(target) && !hasAllowedHostBoundary(text, end)) {
            append(text.substring(next.range.first, end)); cursor = end; continue
        }
        val host = runCatching { URI(target).host }.getOrNull()
        if (host.isNullOrBlank() || !isOpenable(target, host)) { append(text.substring(next.range.first, end)); cursor = end; continue }
        pushStringAnnotation("explanation-url", target)
        withStyle(SpanStyle(fontWeight = FontWeight.Medium, textDecoration = TextDecoration.Underline)) {
            append(label)
            if (label != target) append(" ($host)")
        }
        pop()
        cursor = end
    }
}

private fun isOpenable(address: String, host: String): Boolean {
    val uri = runCatching { URI(address) }.getOrNull() ?: return false
    if (address.endsWith('#') || address.endsWith('?')) return false
    val scheme = uri.scheme?.lowercase() ?: return false
    if (scheme != "http" && scheme != "https" || uri.userInfo != null) return false
    val authority = authorityOf(address)
    val parts = authority.split(":", limit = 2)
    val name = parts.firstOrNull() ?: return false
    if (name.isEmpty() || !name.all { it.code < 128 && (it.isLetterOrDigit() || it == '.' || it == '-') } || name.lowercase() != host.lowercase()) return false
    if (parts.size == 2 && (parts[1].length !in 1..5 || !parts[1].all { it.isDigit() })) return false
    val labels = name.trimEnd('.').split('.')
    val checked = labels
    if (checked.isEmpty() || checked.any { it.isEmpty() || it.startsWith('-') || it.endsWith('-') }) return false
    val bare = name.trimEnd('.').lowercase()
    if (!bare.contains('.') || listOf("localhost", "local", "home.arpa", "internal", "lan", "test", "example", "invalid").any { bare == it || bare.endsWith(".$it") }) return false
    val last = checked.last()
    if (last.all { it.isDigit() }) {
        if (name.endsWith('.') || checked.size != 4) return false
        val octets = checked.mapNotNull { it.toIntOrNull()?.takeIf { value -> it == "0" || !it.startsWith('0') && value <= 255 } }
        if (octets.size != 4) return false
        val first = octets[0]; val second = octets[1]
        if (first == 0 || first == 10 || first == 127 || first == 169 && second == 254 || first == 192 && second == 168 || first in 224..255 || first == 172 && second in 16..31 || first == 100 && second in 64..127 || first == 198 && second in 18..19) return false
    }
    return true
}

private fun authorityOf(address: String): String {
    val start = address.indexOf("://").takeIf { it >= 0 }?.plus(3) ?: return ""
    return address.substring(start).takeWhile { it != '/' && it != '?' && it != '#' }
}

private fun isHostOnly(address: String): Boolean = authorityOf(address).isNotEmpty() && address.length == address.indexOf("://") + 3 + authorityOf(address).length

private fun hasAllowedHostBoundary(text: String, index: Int): Boolean {
    if (index >= text.length) return true
    val character = text[index]
    return character.isWhitespace() || character in ".,;:!?')]}"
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
