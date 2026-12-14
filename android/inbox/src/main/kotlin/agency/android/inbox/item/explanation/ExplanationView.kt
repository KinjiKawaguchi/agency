package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.*
import agency.android.inbox.InboxWords
import agency.android.inbox.item.explanation.page.PageNews
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** Author text and isolated static mocks within the post, separate from application controls. */
@Composable
internal fun ExplanationView(explanation: Explanation, author: String, words: InboxWords, wide: Boolean, onPageNews: (PageNews) -> Unit = {}) {
    Column(Modifier.fillMaxWidth().testTag("rich-explanation"), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        if (explanation.summary.isNotBlank()) ExplanationText(explanation.summary, style = MaterialTheme.typography.bodyLarge)
        explanation.page?.let { PageFrame(it, author, words, wide, LocalPageLibraries.current, onNews = onPageNews) }
        BackgroundView(explanation.background, words)
        explanation.partRows(wide).forEachIndexed { index, parts ->
            Row(Modifier.fillMaxWidth().testTag("explanation-row:$index"), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                parts.forEach { part ->
                    Column(Modifier.weight(1f)) { PartView(part, author, words) }
                }
            }
        }
    }
}

@Composable
private fun BackgroundView(background: Background, words: InboxWords) {
    if (!background.hasContent) return
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        PartHeading(words.text("explanation.background"))
        listOf("about" to background.about, "whyNow" to background.whyNow,
            "ifNobodyDecides" to background.ifNobodyDecides).forEach { (key, text) ->
            if (text.isNotBlank()) BackgroundRow(words.text("explanation.$key"), text)
        }
        if (background.terms.isNotEmpty()) {
            BackgroundHeading(words.text("explanation.terms"))
            background.terms.forEach {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    // A term is drawn as the other background headings are, muted; it may hold an address, so it is linked text.
                    ExplanationText(it.term, style = MaterialTheme.typography.labelMedium.copy(color = MaterialTheme.colorScheme.onSurfaceVariant))
                    ExplanationText(it.meaning, style = MaterialTheme.typography.bodyMedium)
                }
            }
        }
    }
}

@Composable
private fun BackgroundRow(heading: String, text: String) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        BackgroundHeading(heading)
        ExplanationText(text, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun BackgroundHeading(text: String) {
    Text(text, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun PartHeading(text: String?) {
    if (!text.isNullOrBlank()) Text(text, fontWeight = FontWeight.Medium, style = MaterialTheme.typography.labelLarge)
}

@Composable
internal fun ExplanationHeading(text: String?, style: androidx.compose.ui.text.TextStyle = MaterialTheme.typography.labelLarge) {
    if (!text.isNullOrBlank()) ExplanationText(text, style = style.copy(fontWeight = FontWeight.Medium))
}

@Composable
private fun PartView(part: Part, author: String, words: InboxWords) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        when (part) {
            is Part.Text -> { ExplanationHeading(part.title); ExplanationText(part.text, style = MaterialTheme.typography.bodyMedium, tone = part.tone) }
            is Part.Delta -> DeltaView(part, words)
            is Part.Table -> TableView(part, words)
            is Part.Bars -> BarsView(part)
            is Part.Mock -> {
                PartHeading(words.text("explanation.mockBy", "author" to author))
                MockView(part)
            }
            is Part.Checklist -> ChecklistView(part, words)
            is Part.Caution -> {
                PartHeading(words.text("explanation.caution", "author" to author))
                ExplanationText(part.text, style = MaterialTheme.typography.bodyMedium)
            }
            is Part.Source -> {
                PartHeading(words.text("explanation.source"))
                ExplanationText(part.text, modifier = Modifier.testTag("explanation-source"), style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}
