package agency.android.organization.state

import agency.android.client.organization.OrganizationChart
import agency.android.organization.tasks.*
import agency.android.organization.goal.*
import agency.android.organization.outcomes.*
import agency.android.organization.budget.*
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.organization.state.*
import androidx.compose.runtime.*

/** No timer survives closing the page, backgrounding the app, or replacing the admitted session. */
@Composable
internal fun UnitPageRoute(chart: OrganizationChart, unit: String, source: UnitStates, showBack: Boolean, onBack: () -> Unit,
    tasks: agency.android.client.organization.tasks.UnitTasks? = null,
    budgets: agency.android.client.organization.budget.UnitBudgetReads? = null,
    outcomes: agency.android.client.organization.outcomes.OutcomeReads? = null, targetsSupported: Boolean = false,
    initialTab: String = "state", onBudgetUnit: (String) -> Unit = {}) {
    var tab by remember(source, tasks, budgets, outcomes, chart.org, unit) { mutableStateOf(initialTab) }
    var attempt by remember(tasks, chart.org) { mutableIntStateOf(0) }
    val taskRead = rememberTasksReading(tasks, chart.org, tab == "tasks", attempt)
    val tasksVisible = taskRead is TasksReading.Answer && taskRead.read != TasksRead.Denied
    var budgetAttempt by remember(budgets, chart.org) { mutableIntStateOf(0) }
    val budgetRead = rememberBudgetReading(budgets, chart, unit, tab == "budget", budgetAttempt)
    val resultsNumbers = rememberGoalNumbers(outcomes, chart.org, tab == "results").let { value ->
        when (value) {
            GoalNumbers.Loading -> ResultsNumbers.Loading
            is GoalNumbers.Answer -> ResultsNumbers.Answer(value.read)
        }
    }
    val resultsVisible = outcomes != null && (resultsNumbers !is ResultsNumbers.Answer || resultsNumbers.read != agency.android.client.organization.outcomes.OutcomesRead.Denied)
    val selected = when { tab == "goal" && targetsSupported -> "goal"; tab == "budget" && budgetRead.visible -> "budget"; tab == "tasks" && tasksVisible -> "tasks"; tab == "results" && resultsVisible -> "results"; else -> "state" }
    val numbers = rememberGoalNumbers(outcomes, chart.org, selected == "goal")
    val (agents, flows) = rememberUnitStateReading(chart, unit, source, selected)
    UnitPageFrame(chart, unit, showBack, onBack, selected, tasksVisible, { tab = it }, budgetVisible = budgetRead.visible, goalVisible = targetsSupported, resultsVisible = resultsVisible) {
        if (selected == "goal") GoalPanel(chart, unit, numbers)
        else if (selected == "results") ResultsPanel(resultsNumbers)
        else if (selected == "budget") UnitBudgetPanel(chart, unit, budgetRead, { budgetAttempt++ }, onBudgetUnit)
        else if (selected == "tasks") UnitTasksPanel(chart, unit, taskRead) { attempt++ }
        else UnitStatePanel(chart, unit, agents, flows)
    }
}
