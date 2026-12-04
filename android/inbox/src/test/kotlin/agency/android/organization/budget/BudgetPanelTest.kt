package agency.android.organization.budget

import agency.android.client.node.Failure
import agency.android.client.organization.budget.*
import agency.android.inbox.InboxTheme
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class BudgetPanelTest {
    @get:Rule val compose = createComposeRule()
    @Test fun loadingFailureAndDeniedAreNotAnUnsetBudgetOrZero() {
        var read by mutableStateOf(BudgetSnapshot())
        var retries = 0
        compose.setContent { InboxTheme { Column { UnitBudgetPanel(chart(), "root", read, { retries++ }, {}) } } }
        compose.onNodeWithTag("budget-weekly-loading").assertExists()
        compose.onNodeWithText("This unit’s weekly budget has not been set yet.").assertDoesNotExist()
        compose.runOnIdle { read = deniedSnapshot().copy(units = loaded(BudgetRead.Failed(Failure.TRANSPORT))) }
        compose.onNodeWithTag("budget-weekly-retry").performClick(); assertEquals(1, retries)
        compose.onNodeWithText("$0").assertDoesNotExist()
        compose.runOnIdle { read = deniedSnapshot() }
        compose.onNodeWithText("This week’s budget and spend").assertDoesNotExist()
    }
    @Test fun readableSpendOnALeafSurvivesARefusedUnitBudgetWithoutClaimingUnset() {
        val read = deniedSnapshot().copy(spend = loaded(BudgetRead.Ready(listOf(team("app", 12.5)))))
        compose.setContent { InboxTheme { Column { UnitBudgetPanel(chart(), "app", read, {}, {}) } } }
        compose.onNodeWithTag("budget-spent").assertExists()
        compose.onNodeWithText("This unit’s weekly budget has not been set yet.").assertDoesNotExist()
    }
    @Test fun unsetPrecedesAmountAndWriteControlsAreAbsent() {
        val read = deniedSnapshot().copy(units = loaded(BudgetRead.Ready(budgets(cap = null))))
        compose.setContent { InboxTheme { Column { UnitBudgetPanel(chart(), "app", read, {}, {}) } } }
        val unset = compose.onNodeWithText("This unit’s weekly budget has not been set yet.").fetchSemanticsNode().boundsInRoot
        val amount = compose.onNodeWithTag("budget-spent").fetchSemanticsNode().boundsInRoot
        assertTrue(unset.top < amount.top)
        compose.onNodeWithText("Edit").assertDoesNotExist()
        compose.onNodeWithText("Set budget").assertDoesNotExist()
    }
    @Test fun allocationAndSubscriptionsStayWhenSpendIsRefused() {
        val read = deniedSnapshot().copy(units = loaded(BudgetRead.Ready(budgets())), funding = loaded(BudgetRead.Ready(funding())))
        compose.setContent { InboxTheme { Column(Modifier.verticalScroll(rememberScrollState())) {
            UnitBudgetPanel(chart(), "root", read, {}, {})
        } } }
        compose.onNodeWithText("Budget allocation").assertExists()
        compose.onNodeWithText("Not set").assertExists()
        compose.onNodeWithText("Subscriptions").performScrollTo().assertExists()
        compose.onNodeWithText("Threshold 80%").assertExists()
        compose.onNodeWithText("This node has no subscriptions to show.").assertDoesNotExist()
    }
    @Test fun capReachedHasNoticeWithoutZeroExcessAndPartialHasNoRemaining() {
        var partial by mutableStateOf(false)
        compose.setContent { InboxTheme { Column {
            val row = UnitBudget("root", BudgetAmount(50.0, 50, "over", partial), null, false)
            UnitBudgetPanel(chart(), "root", deniedSnapshot().copy(units = loaded(BudgetRead.Ready(budgets().copy(units = listOf(row))))), {}, {})
        } } }
        compose.onNodeWithText("The budget has been exceeded").assertExists()
        compose.onNodeWithText("$0 over").assertDoesNotExist()
        compose.runOnIdle { partial = true }
        compose.onNodeWithText("Only the amounts that could be read are shown.").assertExists()
        compose.onNodeWithText("$0 left").assertDoesNotExist()
    }
    @Test fun unitLinksOpenBuiltBudgetDestinationAndRemoteHasNoHomeThreshold() {
        var selected = ""
        val home = funding().nodes.single()
        val data = funding().copy(nodes = listOf(home.copy(isHome = false)))
        val read = deniedSnapshot().copy(units = loaded(BudgetRead.Ready(budgets())), funding = loaded(BudgetRead.Ready(data)))
        compose.setContent { InboxTheme { Column(Modifier.verticalScroll(rememberScrollState())) {
            UnitBudgetPanel(chart(), "root", read, {}, { selected = it })
        } } }
        compose.onNodeWithTag("budget-unit-app").performScrollTo().performClick(); assertEquals("app", selected)
        compose.onNodeWithText("Subscriptions").performScrollTo()
        compose.onNodeWithText("Threshold 80%").assertDoesNotExist()
    }
}
internal fun deniedSnapshot() = BudgetSnapshot(loaded(BudgetRead.Denied), loaded(BudgetRead.Denied), loaded(BudgetRead.Denied))
internal fun <T> loaded(read: BudgetRead<T>): BudgetLoad<T> = BudgetLoad.Answer(read)
internal fun funding(): BudgetFunding {
    val source = FundingSource("one", "Source", "subscription", listOf(FundingWindow("sevenDay", 91, "2026-11-30T00:00:00Z")), emptyList())
    return BudgetFunding(listOf(FundingNode("https://home.example.test", "Home", true, FundingReading.Read(listOf(source)))), mapOf("one" to 80))
}
