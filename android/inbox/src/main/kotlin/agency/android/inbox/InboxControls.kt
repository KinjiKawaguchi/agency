package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.text.shownLabel
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun InboxControls(snapshot: InboxSnapshot?, entries: List<InboxEntry>?, conditions: InboxConditions, words: InboxWords,
    partialRead: Boolean = false, onChange: (InboxConditions) -> Unit) {
    var filtersOpen by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(conditions.query, { onChange(conditions.copy(query = it)) }, modifier = Modifier.weight(1f),
                placeholder = { Text(words.text("search")) }, singleLine = true,
                enabled = snapshot != null, textStyle = MaterialTheme.typography.bodyMedium)
            OutlinedButton(onClick = { filtersOpen = true }, enabled = snapshot != null, modifier = Modifier.heightIn(min = 56.dp)) {
                Text(words.text("filter"))
            }
        }
        val chips = conditionChips(snapshot, conditions, words)
        if (chips.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            chips.forEach { chip -> InputChip(selected = true, onClick = { onChange(chip.remove()) },
                label = { Text(chip.label, maxLines = 1) }, trailingIcon = { Text("×") },
                modifier = Modifier.semantics { contentDescription = words.text("applied.drop", "what" to chip.label) }) }
            if (chips.size >= 2) TextButton(onClick = { onChange(InboxConditions()) }) { Text(words.text("applied.clear")) }
        }
        if (chips.isNotEmpty() && entries != null) {
            val count = entries.count(conditions::matches)
            val key = when {
                !partialRead -> "applied.results"
                count == 1 -> "applied.matching.one"
                else -> "applied.matching"
            }
            Text(words.text(key, "shown" to count, "all" to entries.size),
                style = MaterialTheme.typography.bodySmall)
        }
        KindChoices(conditions, words, snapshot != null, onChange)
    }
    if (filtersOpen && snapshot != null) InboxFilters(snapshot, entries.orEmpty(), conditions, words, onChange) { filtersOpen = false }
}

private data class ConditionChip(val label: String, val remove: () -> InboxConditions)

private fun conditionChips(snapshot: InboxSnapshot?, conditions: InboxConditions, words: InboxWords): List<ConditionChip> {
    val places = snapshot?.me?.orgs.orEmpty().flatMap { org ->
        listOf(org.id to words.text("filters.orgAll", "org" to shownLabel(org.label))) +
            org.teams.map { "${org.id}/${it.id}" to "${shownLabel(org.label)} / ${shownLabel(it.label)}" }
    }.toMap()
    return listOfNotNull(if (conditions.needle.isEmpty()) null else ConditionChip(words.text("applied.query", "words" to conditions.needle)) { conditions.copy(query = "") }) +
        conditions.places.map { place -> ConditionChip(places[place] ?: shownLabel(place)) { conditions.copy(places = conditions.places - place) } } +
        conditions.authors.map { author -> ConditionChip(author) { conditions.copy(authors = conditions.authors - author) } } +
        listOfNotNull(conditions.kind?.let { kind -> ConditionChip(words.text(kind.wordKey)) { conditions.copy(kind = null) } },
            if (conditions.order == InboxOrder.RECENT) null else ConditionChip(words.text("filters.sortWaiting")) { conditions.copy(order = InboxOrder.RECENT) })
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun InboxFilters(snapshot: InboxSnapshot, entries: List<InboxEntry>, conditions: InboxConditions, words: InboxWords, onChange: (InboxConditions) -> Unit, onClose: () -> Unit) {
    AlertDialog(onDismissRequest = onClose, title = { Text(words.text("filter")) }, confirmButton = {
        TextButton(onClick = onClose) { Text(words.text("bar.close")) }
    }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(words.text("filters.places"))
            snapshot.me.orgs.forEach { org -> OrgFilters(org, conditions, words, onChange) }
            Text(words.text("filters.froms"))
            AuthorFilters(entries.mapNotNull { it.author }.distinct(), conditions, onChange)
            Text(words.text("filters.sort"))
            InboxOrder.entries.forEach { order ->
                FilterChip(conditions.order == order, { onChange(conditions.copy(order = order)) },
                    label = { Text(words.text(if (order == InboxOrder.RECENT) "filters.sortRecent" else "filters.sortWaiting")) })
            }
        }
    })
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AuthorFilters(authors: List<String>, conditions: InboxConditions, onChange: (InboxConditions) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        authors.forEach { author ->
            FilterChip(author in conditions.authors, { onChange(conditions.copy(authors = conditions.authors.toggled(author))) }, label = { Text(author) })
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun OrgFilters(org: Org, conditions: InboxConditions, words: InboxWords, onChange: (InboxConditions) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        FilterChip(org.id in conditions.places, { onChange(conditions.copy(places = conditions.places.toggled(org.id))) },
            label = { Text(words.text("filters.orgAll", "org" to shownLabel(org.label))) })
        org.teams.forEach { team ->
            val key = "${org.id}/${team.id}"
            FilterChip(key in conditions.places, { onChange(conditions.copy(places = conditions.places.toggled(key))) },
                label = { Text(shownLabel(team.label)) })
        }
    }
}

@Composable
private fun KindChoices(conditions: InboxConditions, words: InboxWords, enabled: Boolean, onChange: (InboxConditions) -> Unit) {
    Row(Modifier.background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(8.dp))
        .padding(3.dp).height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        (listOf(null) + InboxGroup.entries).forEach { kind ->
            val chosen = conditions.kind == kind
            val surface = if (chosen) MaterialTheme.colorScheme.surface else Color.Transparent
            TextButton(onClick = { onChange(conditions.copy(kind = kind)) }, enabled = enabled,
                modifier = Modifier.weight(1f).fillMaxHeight().heightIn(min = 40.dp)
                    .testTag("kind:${kind?.name ?: "ALL"}").semantics { selected = chosen },
                contentPadding = PaddingValues(horizontal = 2.dp, vertical = 4.dp), shape = RoundedCornerShape(6.dp),
                colors = ButtonDefaults.textButtonColors(containerColor = surface, disabledContainerColor = surface,
                    contentColor = if (chosen) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant)) {
                Text(words.text(kind?.wordKey ?: "kinds.all"), fontSize = 12.sp, textAlign = TextAlign.Center)
            }
        }
    }
}
