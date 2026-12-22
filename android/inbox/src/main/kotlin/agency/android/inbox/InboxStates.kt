package agency.android.inbox

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
internal fun InboxSummary(words: InboxWords, requests: Int?, waiting: Int?) {
    val sentence = words.text("summary", "requests" to "{requests}", "waiting" to "{waiting}")
    val values = mapOf("requests" to requests, "waiting" to waiting)
    val content = buildAnnotatedString {
        val pattern = Regex("\\{(requests|waiting)\\}")
        var start = 0
        pattern.findAll(sentence).forEach { match ->
            append(sentence.substring(start, match.range.first))
            val key = match.groupValues[1]
            values[key]?.let { append(it.toString()) } ?: appendInlineContent(key, "…")
            start = match.range.last + 1
        }
        append(sentence.substring(start))
    }
    val inline = values.keys.associateWith {
        InlineTextContent(Placeholder(22.sp, 12.sp, PlaceholderVerticalAlign.TextCenter)) { SkeletonBar(Modifier.fillMaxSize()) }
    }
    Text(content, inlineContent = inline, style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun InboxSkeleton(words: InboxWords) {
    LazyColumn(Modifier.semantics { contentDescription = words.text("loading") }, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item { Text(words.text("kinds.request"), style = MaterialTheme.typography.labelLarge) }
        items(3) {
            OutlinedCard(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    SkeletonBar(Modifier.width(88.dp).height(16.dp))
                    SkeletonBar(Modifier.fillMaxWidth(.85f).height(22.dp))
                    SkeletonBar(Modifier.fillMaxWidth(.6f).height(16.dp))
                }
            }
        }
    }
}

@Composable
private fun SkeletonBar(modifier: Modifier) {
    Box(modifier.background(MaterialTheme.colorScheme.onSurface.copy(alpha = .12f), RoundedCornerShape(4.dp)))
}

@Composable
internal fun InboxFailure(words: InboxWords, onRetry: () -> Unit) {
    OutlinedCard(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text("failed.title"), style = MaterialTheme.typography.titleMedium)
            OutlinedButton(onClick = onRetry) { Text(words.text("failed.retry")) }
        }
    }
}

@Composable
internal fun InboxEmpty(words: InboxWords, narrowed: Boolean, onClear: () -> Unit) {
    val prefix = if (narrowed) "noMatch" else "empty"
    OutlinedCard(Modifier.fillMaxWidth()) {
        Column(Modifier.fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("✓", fontSize = 32.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(words.text("$prefix.title"), style = MaterialTheme.typography.titleMedium)
            Text(words.text("$prefix.text"), style = MaterialTheme.typography.bodyMedium)
            if (narrowed) TextButton(onClick = onClear) { Text(words.text("noMatch.clear")) }
        }
    }
}
