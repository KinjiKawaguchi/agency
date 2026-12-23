package agency.android.organization.member

import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.state.UnitStates
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.BudgetFormat
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.coroutines.CoroutineContext

/**
 * What the viewer's own page says of the requests that wait for their answer in the teams of the org, as the node lists them (`mine`): by team, a team that could not
 * be read named, and never a total that claims to be the whole when one could not be read; nothing is said as none for what is not known.
 * Where one waits or more, `onOpenInbox` is offered as the way to them.
 */
@Composable
internal fun WaitingOnYou(chart: OrganizationChart, source: UnitStates, words: OrganizationWords, reads: CoroutineContext, onOpenInbox: (() -> Unit)? = null) {
    val teams = chart.units.filter { it.team != null }.map { it.id }
    WaitingSection(chart, waitingOf(teams, rememberWaitingReads(source, chart.org, teams, reads)), words, onOpenInbox)
}

@Composable
internal fun WaitingSection(chart: OrganizationChart, reading: WaitingReading, words: OrganizationWords, onOpenInbox: (() -> Unit)? = null) {
    Section(words.text("person.waiting.title")) {
        when (reading) {
            WaitingReading.Awaiting -> LinearProgressIndicator(Modifier.width(80.dp).height(3.dp).testTag("member-waiting-loading"))
            is WaitingReading.Known -> Said(chart, reading, words, onOpenInbox)
        }
    }
}

@Composable
private fun Said(chart: OrganizationChart, reading: WaitingReading.Known, words: OrganizationWords, onOpenInbox: (() -> Unit)?) {
    val locale = LocalConfiguration.current.locales[0]
    val label = { team: String -> shownLabel(chart.units.find { it.id == team }?.label ?: team) }
    val counted = reading.perTeam.map { words.text("person.waiting.team", "team" to label(it.team), "count" to it.count) }
    val separator = if (locale.language == "ja") "、" else ", "
    val total = reading.perTeam.sumOf { it.count }
    val unread = if (reading.unread.isEmpty()) null else words.text("person.waiting.teamsUnread", "teams" to BudgetFormat(locale).names(reading.unread.map(label)))
    val said = when {
        unread != null && reading.perTeam.isEmpty() -> unread
        unread != null -> words.text("person.waiting.partial", "teams" to counted.joinToString(separator)) + " " + unread
        total == 0 -> words.text("person.waiting.none")
        else -> words.text(if (total == 1) "person.waiting.some.one" else "person.waiting.some.many", "count" to total, "teams" to counted.joinToString(separator))
    }
    Text(said, color = if (unread == null && total == 0) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface)
    if (onOpenInbox != null && total > 0) TextButton(onOpenInbox, contentPadding = PaddingValues(0.dp)) { Text(words.text("person.waiting.inbox")) }
}
