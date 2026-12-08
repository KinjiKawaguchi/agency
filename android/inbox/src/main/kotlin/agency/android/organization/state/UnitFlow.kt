package agency.android.organization.state

import agency.android.client.organization.OrganizationChart
import agency.android.client.text.shownLabel
import agency.android.client.organization.state.*
import agency.android.organization.OrganizationWords
import agency.android.organization.teamsUnder
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

@Composable
internal fun UnitFlow(chart: OrganizationChart, unit: String, flows: Map<String, FlowReading>, words: OrganizationWords) {
    val teams = teamsUnder(chart, unit)
    val shown = teams.flatMap { team -> flows[team.id]?.events.orEmpty().map { team.label to it } }
        .sortedBy { wireInstant(it.second.at) }.takeLast(40).reversed()
    val pending = teams.any { flows[it.id]?.answer == null }
    val unread = teams.filter { flows[it.id]?.answer != null && flows[it.id]?.answer !is UnitRead.Ready }.map { it.label }
    val language = LocalConfiguration.current.locales[0].language
    UnitColumnHeading(words.text("state.flow.title"))
    if (shown.isEmpty() && pending) {
        LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 12.dp).testTag("unit-events-loading"))
    } else if (shown.isEmpty() && unread.isEmpty()) {
        Text(words.text("state.flow.empty"), Modifier.padding(top = 8.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    shown.forEach { (team, event) ->
        Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(unitTime(event.at, words, clock = true), Modifier.width(62.dp), style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
            Column(Modifier.weight(1f)) {
                if (teams.size > 1) Text(agency.android.client.text.shownLabel(team), style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                EventLine(event, words)
            }
        }
        HorizontalDivider()
    }
    if (unread.isNotEmpty()) Text(words.text("state.flow.unread", "teams" to teamNames(unread, language)),
        Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun EventLine(event: UnitEvent, words: OrganizationWords) {
    when (event) {
        is UnitEvent.Message -> {
            Text(words.text("state.flow.from", "from" to event.from, "to" to event.to), fontWeight = FontWeight.Bold)
            Text(event.summary.ifEmpty { words.text("state.flow.messageTo") }, style = MaterialTheme.typography.bodySmall)
        }
        is UnitEvent.Item -> {
            val line = when (event.kind) {
                "itemAdded" -> if (event.assignee == null) words.text("state.flow.added", "ref" to event.ref)
                    else words.text("state.flow.addedFor", "ref" to event.ref, "who" to event.assignee!!)
                "statusChanged" -> words.text("state.flow.changed", "ref" to event.ref,
                    "from" to words.text("state.status.${event.from}"), "to" to words.text("state.status.${event.to}"))
                "prOpened" -> words.text("state.flow.opened", "ref" to event.ref)
                else -> words.text("state.flow.merged", "ref" to event.ref)
            }
            Text(line)
            Text(event.title, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
internal fun unitTime(value: String, words: OrganizationWords, clock: Boolean = false): String {
    val instant = wireInstant(value) ?: return words.text("time.unknown")
    val locale = LocalConfiguration.current.locales[0]
    val format = if (clock) DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT) else DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT)
    return format.withLocale(locale).withZone(ZoneId.systemDefault()).format(instant)
}

internal fun teamNames(values: List<String>, language: String): String {
    val names = values.map(::shownLabel)
    return if (language == "ja") names.joinToString("、") else when (names.size) {
        0 -> ""
        1 -> names.single()
        2 -> names.joinToString(" and ")
        else -> names.dropLast(1).joinToString(", ") + " and " + names.last()
    }
}
