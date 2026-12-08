package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
import agency.android.client.text.shownLabel
import agency.android.organization.*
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
internal fun OrganizationBrowser(read: OrganizationTreeRead, onRetry: (String?) -> Unit, source: UnitStates,
    reads: CoroutineContext = Dispatchers.IO, talk: OrganizationTalk? = null, tasks: agency.android.client.organization.tasks.UnitTasks? = null,
    progress: agency.android.client.organization.progress.ProjectProgressReads? = null,
    budgets: agency.android.client.organization.budget.BudgetReads? = null,
    funding: agency.android.client.organization.budget.FundingReads? = null,
    outcomes: agency.android.client.organization.outcomes.OutcomesReads? = null) {
    val links = rememberUnitTalkLinks(talk, reads)
    var selection by remember { mutableStateOf<TreePosition?>(null) }
    BackHandler(enabled = selection != null) { selection = null }
    val scroll = rememberLazyListState()
    val chart = (read as? Reading.Complete)?.value?.find { it.org.id == selection?.org }
        ?.state?.let { (it as? Reading.Complete)?.value as? ChartRead.Ready }?.chart
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 720.dp
        Row(Modifier.fillMaxSize()) {
            if (wide || selection == null) OrganizationTreeScreen(read, onRetry,
                { org, unit -> selection = TreePosition(org, unit) },
                Modifier.then(if (wide) Modifier.width(360.dp) else Modifier.fillMaxWidth()), scroll)
            if (selection != null && chart != null) {
                key(selection) { UnitPageRoute(chart, selection!!.unit, source, !wide, reads, links, tasks = tasks, progress = progress, budgets = budgets, funding = funding, outcomes = outcomes, onBack = { selection = null }) }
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
    content: @Composable () -> Unit) {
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
                Text(words.text("page.head", "name" to shownLabel(it.label)), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())
                .semantics { contentDescription = words.text("page.tabsLabel", "name" to shownLabel(found.label)) }) {
                tabs.forEach { tab -> Column(Modifier.widthIn(min = 72.dp).width(IntrinsicSize.Max)) {
                    Tab(selected = selectedTab == tab, onClick = { onTab(tab) }, text = { Text(words.text("page.tabs.$tab")) })
                    if (selectedTab == tab) HorizontalDivider(thickness = 2.dp, color = MaterialTheme.colorScheme.onSurface)
                } }
            }
            HorizontalDivider()
            content()
        }
    }
}
