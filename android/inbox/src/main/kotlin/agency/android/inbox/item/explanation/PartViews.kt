package agency.android.inbox.item.explanation

import agency.android.client.inbox.explanation.Part
import agency.android.inbox.InboxWords
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.Alignment
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

@Composable
internal fun DeltaView(part: Part.Delta, words: InboxWords) {
    PartHeading(part.title)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val narrow = maxWidth < 360.dp
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            part.rows.forEach { row ->
                if (narrow) Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(row.label, style = MaterialTheme.typography.bodyMedium)
                    DeltaValue(row, words, Modifier.fillMaxWidth())
                } else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(row.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    DeltaValue(row, words, Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun DeltaValue(row: agency.android.client.inbox.explanation.DeltaRow, words: InboxWords, modifier: Modifier) {
    Column(modifier, horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text("${row.from} ${words.text("explanation.deltaTo")} ${row.to}",
            style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.End)
        row.effect?.let { effect ->
            val key = if (effect == "better") "effectBetter" else "effectWorse"
            Text(words.text("explanation.$key"), style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.End)
        }
    }
}

@Composable
internal fun TableView(part: Part.Table, words: InboxWords) {
    ExplanationHeading(part.title)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val tableWidth = maxOf(140.dp * part.columns.size, maxWidth)
        Column(Modifier.horizontalScroll(rememberScrollState()).testTag("explanation-table")) {
            TableRow(part.columns, part.recommended, words, true, tableWidth)
            part.rows.forEachIndexed { at, row -> HorizontalDivider(); TableRow(row, part.recommended, words, false, tableWidth, part.tones.filter { it.row == at }.associate { it.column to it.tone }) }
        }
    }
}

@Composable
private fun TableRow(cells: List<String>, recommended: Int?, words: InboxWords, header: Boolean, tableWidth: Dp, tones: Map<Int, agency.android.client.inbox.explanation.Tone> = emptyMap()) {
    Row(Modifier.width(tableWidth)) {
        cells.forEachIndexed { index, cell ->
            val background = if (index == recommended) MaterialTheme.colorScheme.surfaceContainer else MaterialTheme.colorScheme.surface
            Column(Modifier.weight(1f).background(background).padding(8.dp)) {
                ExplanationText(cell, style = if (header || index == 0) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium, tone = tones[index])
                if (header && index == recommended) Text(words.text("explanation.recommended"), style = MaterialTheme.typography.labelSmall)
            }
        }
    }
}

@Composable
internal fun BarsView(part: Part.Bars) {
    PartHeading(part.title)
    part.items.forEach { item ->
        val number = part.number(item) + part.unit.orEmpty()
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(item.label, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall)
                Text(number, style = MaterialTheme.typography.labelLarge)
            }
            Box(Modifier.fillMaxWidth().height(6.dp).background(MaterialTheme.colorScheme.surfaceContainerHighest)
                .semantics { contentDescription = "${item.label}: $number" }) {
                Box(Modifier.fillMaxWidth(part.fill(item)).fillMaxHeight().background(MaterialTheme.colorScheme.outline))
            }
        }
    }
}

@Composable
internal fun ChecklistView(part: Part.Checklist, words: InboxWords) {
    ExplanationHeading(part.title)
    part.items.forEach { item ->
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text(if (item.done) "explanation.done" else "explanation.todo"), style = MaterialTheme.typography.labelSmall)
            ExplanationText(item.text, style = MaterialTheme.typography.bodyMedium)
        }
    }
}
