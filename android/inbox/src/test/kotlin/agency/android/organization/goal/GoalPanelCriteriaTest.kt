package agency.android.organization.goal

import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.*
import agency.android.inbox.InboxTheme
import agency.android.organization.outcomes.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class GoalPanelCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @Test fun unreadNumbersDoNotHideTargetsOrClaimEmpty() {
        var read by mutableStateOf<GoalNumbers>(GoalNumbers.Loading)
        compose.setContent { InboxTheme { Column(Modifier.fillMaxSize()) { GoalPanel(goalChart(), "app", read) } } }
        compose.onNodeWithText("Target 40, by Dec 31, 2026").assertExists()
        compose.onNodeWithText("This unit has no target for this KPI.").assertExists()
        compose.onAllNodesWithTag("goal-numbers-loading").assertCountEquals(2)
        compose.runOnIdle { read = GoalNumbers.Answer(OutcomesRead.Failed(Failure.TRANSPORT)) }
        compose.onNodeWithText("The numbers of the KPIs could not be read.").assertExists()
        compose.onNodeWithText("Target 40, by Dec 31, 2026").assertExists()
        compose.onNodeWithText("No number has been entered yet.").assertDoesNotExist()
        compose.runOnIdle { read = GoalNumbers.Answer(OutcomesRead.Denied) }
        compose.onNodeWithText("The numbers of the KPIs could not be read.").assertDoesNotExist()
        compose.onAllNodesWithTag("goal-numbers-loading").assertCountEquals(0)
        compose.onNodeWithText("Target 40, by Dec 31, 2026").assertExists()
    }
    @Test fun aMissingSeriesIsDifferentFromAnEmptySeries() {
        compose.setContent { InboxTheme { GoalPanel(goalChart(), "app", GoalNumbers.Answer(OutcomesRead.Ready(
            Outcomes("acme", 90, "2026-09-02", "2026-11-30", listOf(KpiSeries(kpi("sales"), emptyList())))))) } }
        compose.onAllNodesWithText("No number has been entered yet.").assertCountEquals(1)
        compose.onNodeWithText("These numbers are for the whole org. Numbers for individual units are not available yet.").assertExists()
        compose.onNodeWithText("0").assertDoesNotExist()
    }
    @Test fun emptyTargetsShowTheApprovedEmptyStateAndNoEditControl() {
        compose.setContent { InboxTheme { GoalPanel(goalChart(), "other", GoalNumbers.Loading) } }
        compose.onNodeWithText("This unit has no targets yet").assertExists()
        compose.onNodeWithText("Edit").assertDoesNotExist()
        compose.onAllNodesWithTag("goal-numbers-loading").assertCountEquals(0)
    }
}
