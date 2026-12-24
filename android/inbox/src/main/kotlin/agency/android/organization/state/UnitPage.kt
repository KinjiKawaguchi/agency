package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.organization.*
import agency.android.organization.member.MemberPage
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers

/** Selection belongs to this admitted organization session, not to an account-independent shell. */
@Composable
internal fun OrganizationBrowser(read: OrganizationTreeRead, onRetry: (String?) -> Unit, page: UnitPageReads,
    reads: CoroutineContext = Dispatchers.IO, talk: OrganizationTalk? = null, marks: Map<String, Set<String>> = emptyMap(), onChartStale: (String) -> Unit = {},
    onOpenInbox: (() -> Unit)? = null) {
    val links = rememberUnitTalkLinks(talk, reads)
    var selection by remember { mutableStateOf<TreePosition?>(null) }
    var member by remember(selection) { mutableStateOf<String?>(null) }
    BackHandler(enabled = selection != null) { selection = null }
    BackHandler(enabled = member != null) { member = null }
    val scroll = rememberLazyListState()
    val branch = (read as? Reading.Complete)?.value?.find { it.org.id == selection?.org }
    val chart = branch?.state?.let { (it as? Reading.Complete)?.value as? ChartRead.Ready }?.chart
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 720.dp
        Row(Modifier.fillMaxSize()) {
            if (wide || selection == null) OrganizationTreeScreen(read, onRetry,
                { org, unit -> selection = TreePosition(org, unit) },
                Modifier.then(if (wide) Modifier.width(360.dp) else Modifier.fillMaxWidth()), scroll, marks, page.convergence, reads)
            if (selection != null && chart != null) {
                key(selection) {
                    val opened = member
                    if (opened == null) UnitPageRoute(chart, selection!!.unit, page, !wide, reads, links, tasksOf = selection!!.tasksOf, onOpenMember = { member = it },
                        onChartStale = { onChartStale(chart.org) }, opensTargets = selection!!.opensTargets,
                        onOpenBelow = { below -> selection = TreePosition(selection!!.org, below, opensTargets = true) }, onBack = { selection = null })
                    else MemberPage(chart, opened, selection!!.unit, branch?.org?.isRoot, onBack = { member = null },
                        onOpenUnit = { unit -> selection = TreePosition(selection!!.org, unit) }, states = page.states, reads = reads, tasks = page.tasks,
                        onOpenTasks = { team, name -> selection = TreePosition(selection!!.org, team, name) }, links = links, onOpenInbox = onOpenInbox)
                }
            } else if (wide) {
                val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
                Text(words.text("page.choose"), Modifier.padding(24.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
internal fun UnitPageFrame(chart: OrganizationChart, unit: String, showBack: Boolean, onBack: () -> Unit,
    selectedTab: String = "state", tabs: List<String> = listOf("state"), onTab: (String) -> Unit = {},
    onOpenMember: ((String) -> Unit)? = null, content: @Composable () -> Unit) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val found = chart.units.find { it.id == unit }
    Column(Modifier.fillMaxSize().testTag("unit-page").verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (showBack) TextButton(onBack, contentPadding = PaddingValues(0.dp)) { Text(words.text("page.back")) }
        if (found == null) {
            Text(words.text("page.notFound.title"), style = MaterialTheme.typography.titleLarge)
            Text(words.text("page.notFound.text"))
        } else {
            Text(shownLabel(found.label), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.semantics { heading() })
            chart.members.find { it.id == found.head }?.let {
                val line = words.text("page.head", "name" to shownLabel(it.label))
                if (onOpenMember == null) Text(line, color = MaterialTheme.colorScheme.onSurfaceVariant)
                else TextButton({ onOpenMember(it.id) }, contentPadding = PaddingValues(0.dp)) { Text(line) }
            }
            // The seats placed in this unit; none where the node does not say the seats.
            chart.seats?.filter { it.unit == unit }?.takeIf { it.isNotEmpty() }?.let { seats -> Column { seats.forEach { SeatRow(it, words) } } }
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())
                .semantics { contentDescription = words.text("page.tabsLabel", "name" to shownLabel(found.label)) }) {
                tabs.forEach { tab -> PageTab(words.text("page.tabs.$tab"), selectedTab == tab) { onTab(tab) } }
            }
            HorizontalDivider()
            content()
        }
    }
}
