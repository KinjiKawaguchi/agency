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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun DeltaView(part: Part.Delta, words: InboxWords) {
    PartHeading(part.title)
    part.rows.forEach { row ->
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(row.label, style = MaterialTheme.typography.bodyMedium)
            Text("${row.from} ${words.text("explanation.deltaTo")} ${row.to}", style = MaterialTheme.typography.bodyLarge)
            row.effect?.let { effect ->
                val key = if (effect == "better") "effectBetter" else "effectWorse"
                Text(words.text("explanation.$key"), style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
internal fun TableView(part: Part.Table, words: InboxWords) {
    PartHeading(part.title)
    Column(Modifier.horizontalScroll(rememberScrollState()).testTag("explanation-table")) {
        TableRow(part.columns, part.recommended, words, true)
        part.rows.forEach { row -> HorizontalDivider(); TableRow(row, part.recommended, words, false) }
    }
}

@Composable
private fun TableRow(cells: List<String>, recommended: Int?, words: InboxWords, header: Boolean) {
    Row {
        cells.forEachIndexed { index, cell ->
            val background = if (index == recommended) MaterialTheme.colorScheme.surfaceContainer else MaterialTheme.colorScheme.surface
            Column(Modifier.width(140.dp).background(background).padding(8.dp)) {
                Text(cell, style = if (header || index == 0) MaterialTheme.typography.labelLarge else MaterialTheme.typography.bodyMedium)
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
    PartHeading(part.title)
    part.items.forEach { item ->
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text(if (item.done) "explanation.done" else "explanation.todo"), style = MaterialTheme.typography.labelSmall)
            Text(item.text, style = MaterialTheme.typography.bodyMedium)
        }
    }
}
