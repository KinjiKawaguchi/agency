package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.state.UnitStates
import agency.android.client.organization.tasks.UnitTasks
import agency.android.client.text.shownLabel
import agency.android.inbox.R
import agency.android.organization.OrganizationWords
import agency.android.organization.state.UnitTalkLinks
import agency.android.organization.state.orgAgentEntry
import agency.android.organization.state.unitTime
import agency.android.organization.tasks.rememberTasksReading
import agency.android.talk.TalkIconButton
import agency.android.talk.TalkWords
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.Clock
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers

/**
 * The page of a person or an agent, opened from the unit page: the kind, the units they are in and what the protocol lets them do today.
 * `via` is the unit it was opened from, which "back" goes to; `isRootNode` is the viewer's node holding the org's root key (`null`: not known).
 * An agent that the node lists for talking has the talk link beside its name, when `links` is given.
 */
@Composable
internal fun MemberPage(chart: OrganizationChart, memberId: String, via: String?, isRootNode: Boolean?,
    onBack: () -> Unit, onOpenUnit: (String) -> Unit, states: UnitStates? = null, reads: CoroutineContext = Dispatchers.IO,
    clock: Clock = Clock.systemUTC(), tasks: UnitTasks? = null, onOpenTasks: (String, String) -> Unit = { _, _ -> },
    links: UnitTalkLinks? = null, onOpenInbox: (() -> Unit)? = null) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val member = chart.members.find { it.id == memberId }
    val from = chart.units.find { it.id == via }?.let { shownLabel(it.label) } ?: words.text("page.back")
    Column(Modifier.fillMaxSize().testTag("member-page").verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.tappable(onBack), verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("person.back", "unit" to from), color = MaterialTheme.colorScheme.primary)
        }
        if (member == null) {
            Text(words.text("person.notFound.title"), style = MaterialTheme.typography.titleLarge, modifier = Modifier.semantics { heading() })
            Text(words.text("person.notFound.text"))
            return@Column
        }
        Name(chart.org, member, links)
        val isAgent = member.kind == ChartMemberKind.AGENT
        var taskAttempt by remember(tasks, chart.org) { mutableIntStateOf(0) }
        val now = rememberNowReads(states, chart, member, chart.viewer, reads, clock)
        val reading = nowReadingOf(member, now.agents)
        val ticketsReading = rememberTasksReading(tasks, chart.org, true, taskAttempt, reads)
        Text(kindLine(member, reading, words), color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (states != null) MemberNow(member, chart.viewer == member.id, reading, recentSectionFor(chart, member, now, ticketsReading, clock), words)
        if (states != null && chart.viewer == member.id) WaitingOnYou(chart, states, words, reads, onOpenInbox)
        val held = heldReadingOf(member, reading, ticketsReading)
        if (states != null && held != null) HeldTasks(chart, member, held, words, { taskAttempt++ }, onOpenTasks)
        Places(chart, member, words, onOpenUnit)
        Permissions(chart, member, isRootNode, words)
    }
}

@Composable
private fun Name(org: String, member: ChartMember, links: UnitTalkLinks?) =
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(shownLabel(member.label), Modifier.weight(1f, fill = false).semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
        links?.targets?.orgAgentEntry(org, member.id)?.let { entry ->
            val talk = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
            TalkIconButton(R.drawable.talk_chat, talk.text("talkToNamed", "label" to shownLabel(entry.label))) { links.open(entry.key) }
        }
    }

@Composable
private fun Places(chart: OrganizationChart, member: ChartMember, words: OrganizationWords, onOpenUnit: (String) -> Unit) {
    val places = placesOf(chart, member)
    if (places.isEmpty()) return
    Section(words.text("person.where.title")) {
        places.forEach { place ->
            val tags = listOf(
                if (places.size > 1) words.text(if (place.isMain) "person.where.main" else "person.where.also") else "",
                if (place.isHead) words.text("person.where.head") else "",
            ).filter { it.isNotEmpty() }
            Row(Modifier.fillMaxWidth().tappable { onOpenUnit(place.unit.id) }, verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween) {
                Text(shownLabel(place.unit.label), color = MaterialTheme.colorScheme.primary)
                Text(tags.joinToString(" · "), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

@Composable
private fun Permissions(chart: OrganizationChart, member: ChartMember, isRootNode: Boolean?, words: OrganizationWords) {
    Section(words.text("person.permissions.title")) {
        permissionsOf(member.kind, chart.viewer == member.id, isRootNode).forEach { permission ->
            Text(words.text("person.permissions.line", "label" to words.text("person.permissions.${permission.key}"),
                "value" to words.text("person.permissions.${permissionValueKey(permission, member.kind)}")))
        }
    }
}

@Composable
internal fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(title, style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
        HorizontalDivider()
        content()
    }
}

/** A tap target of the minimum height whose content starts at the page's edge, whatever the width of its text. */
internal fun Modifier.tappable(onClick: () -> Unit): Modifier = heightIn(min = 48.dp).clickable(role = Role.Button, onClick = onClick)

/** The kind of the member and, when their team knows it, their state and since when. */
@Composable
private fun kindLine(member: ChartMember, reading: NowReading, words: OrganizationWords): String {
    val kind = words.text(if (member.kind == ChartMemberKind.AGENT) "person.kinds.agent" else "person.kinds.person")
    val state = headStateOf(reading) ?: return kind
    val talk = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val since = state.since?.takeIf { state.state != "away" }?.let { " " + words.text("state.agents.since", "time" to unitTime(it, words)) }.orEmpty()
    return "$kind · ${talk.text("states.${state.state}")}$since"
}
