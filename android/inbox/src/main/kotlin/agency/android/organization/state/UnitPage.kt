package agency.android.organization.state

import agency.android.client.organization.*
import agency.android.client.organization.state.*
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

/** Selection belongs to this admitted organization session, not to an account-independent shell. */
@Composable
internal fun OrganizationBrowser(read: OrganizationTreeRead, onRetry: (String?) -> Unit, source: UnitStates, tasks: agency.android.client.organization.tasks.UnitTasks? = null,
    budgets: agency.android.client.organization.budget.UnitBudgetReads? = null,
    outcomes: agency.android.client.organization.outcomes.OutcomeReads? = null, targetsSupported: Boolean = false) {
    var selection by remember { mutableStateOf<TreePosition?>(null) }
    var initialTab by remember { mutableStateOf("state") }
    BackHandler(enabled = selection != null) { selection = null }
    val scroll = rememberLazyListState()
    val chart = (read as? OrganizationTreeRead.Ready)?.branches?.find { it.org.id == selection?.org }
        ?.state?.let { (it as? OrganizationBranchRead.Answer)?.chart as? ChartRead.Ready }?.chart
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 720.dp
        Row(Modifier.fillMaxSize()) {
            if (wide || selection == null) OrganizationTreeScreen(read, onRetry,
                { org, unit -> initialTab = "state"; selection = TreePosition(org, unit) },
                Modifier.then(if (wide) Modifier.width(360.dp) else Modifier.fillMaxWidth()), scroll)
            if (selection != null && chart != null) {
                key(selection) { UnitPageRoute(chart, selection!!.unit, source, !wide, onBack = { selection = null }, tasks = tasks, budgets = budgets, initialTab = initialTab, outcomes = outcomes, targetsSupported = targetsSupported,
                    onBudgetUnit = { initialTab = "budget"; selection = TreePosition(chart.org, it) }) }
            } else if (wide) {
                val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
                Text(words.text("page.choose"), Modifier.padding(24.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
internal fun UnitPageFrame(chart: OrganizationChart, unit: String, showBack: Boolean, onBack: () -> Unit,
    selectedTab: String = "state", tasksVisible: Boolean = false, onTab: (String) -> Unit = {},
    budgetVisible: Boolean = false, goalVisible: Boolean = false, resultsVisible: Boolean = false, content: @Composable () -> Unit) {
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
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).semantics { contentDescription = words.text("page.tabsLabel", "name" to shownLabel(found.label)) }) {
                val tabs = listOf("state") + (if (tasksVisible) listOf("tasks") else emptyList()) + (if (budgetVisible) listOf("budget") else emptyList()) + (if (goalVisible) listOf("goal") else emptyList()) + (if (resultsVisible) listOf("results") else emptyList())
                tabs.forEach { tab -> Column(Modifier.width(96.dp)) {
                    Tab(selected = selectedTab == tab, onClick = { onTab(tab) }, text = { Text(words.text("page.tabs.$tab")) })
                    if (selectedTab == tab) HorizontalDivider(thickness = 2.dp, color = MaterialTheme.colorScheme.onSurface)
                } }
            }
            HorizontalDivider()
            content()
        }
    }
}
