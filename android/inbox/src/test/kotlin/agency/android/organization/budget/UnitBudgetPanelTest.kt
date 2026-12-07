package agency.android.organization.budget

import agency.android.client.node.Failure
import agency.android.client.organization.budget.*
import agency.android.client.reading.PartRead
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #2285: each part draws only what the node gave, and says what it does not know. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitBudgetPanelTest {
    @get:Rule val compose = createComposeRule()
    private val chart = budgetChart()
    private fun team(id: String) = chart.units.first { it.id == id }
    private val noUnits = Reading.Complete(BudgetRead.Denied)
    private val refused = Reading.Complete(TeamSpend.Refused)
    private fun units(vararg rows: UnitBudget) = Reading.Complete(BudgetRead.Ready(unitBudgets(*rows)))
    private fun spend(vararg read: Pair<String, TeamBudget>, missing: List<String> = emptyList()): SpendReading = spendReadingOf(
        read.map { (id, answer) -> team(id) to BudgetRead.Ready(answer) } + missing.map { team(it) to BudgetRead.Failed(Failure.REJECTED) })
    private var retries = 0
    private fun weekly(matcher: SemanticsMatcher) = compose.onNodeWithTag("budget-weekly").onChildren().filter(matcher)
    private fun inPart(tag: String, matcher: SemanticsMatcher) =
        compose.onAllNodes(hasAnyAncestor(hasTestTag(tag)) and matcher, useUnmergedTree = true)

    private fun show(unit: String, spend: SpendReading, units: UnitsReading) =
        compose.setContent { InboxTheme { UnitBudgetPanel(chart, unit, BudgetReadings(spend, units)) { retries++ } } }

    @Test fun theUnitsFrameIsTheNodesRowWithWhatIsLeft() {
        show("dev", spend("app" to teamBudget(1.0)), units(row("dev", 430.25, 500, BudgetState.WARNING), row("app", 1.0), row("web", 1.0)))
        compose.onNodeWithTag("budget-spent").assertTextEquals("$430.25")
        compose.onNodeWithText("Budget $500").assertExists()
        compose.onNodeWithText("$69.75 left").assertExists()
        compose.onNodeWithText("Since Nov 30").assertExists()
        compose.onNodeWithContentDescription("$430.25 spent against a budget of $500").assertExists()
        compose.onNodeWithTag("budget-over").assertDoesNotExist()
    }

    @Test fun anOverBudgetSaysByHowMuchUnlessTheSpendIsPartial() {
        show("dev", spend("app" to teamBudget(1.0)), units(row("dev", 600.4, 500, BudgetState.OVER), row("app", 1.0), row("web", 1.0)))
        compose.onNodeWithText("$100.4 over").assertExists()
        compose.onNodeWithTag("budget-over").assertExists()
        compose.onNodeWithText("$600.4 spent against a weekly budget of $500.").assertExists()
        weekly(hasText("left", substring = true)).assertCountEquals(0)
    }

    @Test fun anExcessTheFormatShowsAsNothingIsNotSaid() {
        show("dev", spend("app" to teamBudget(1.0)), units(row("dev", 500.0004, 500, BudgetState.OVER), row("app", 1.0), row("web", 1.0)))
        compose.onNodeWithTag("budget-over").assertExists()
        weekly(hasText("over", substring = true)).assertCountEquals(0)
    }

    @Test fun aPartialSpendHasNoExactRemainder() {
        show("dev", spend("app" to teamBudget(1.0)), units(row("dev", 430.0, 500, partial = true), row("app", 1.0), row("web", 1.0)))
        compose.onNodeWithText("Only the amounts that could be read are shown.").assertExists()
        weekly(hasText("left", substring = true)).assertCountEquals(0)
        weekly(hasText("over", substring = true)).assertCountEquals(0)
    }

    @Test fun noBudgetIsSaidAndNeverDrawnAsZero() {
        show("studio", spend("studio" to teamBudget(0.0)), units(row("studio", 0.0)))
        compose.onNodeWithText("This unit’s weekly budget has not been set yet.").assertExists()
        compose.onNodeWithTag("budget-spent").assertTextEquals("$0")
        compose.onNodeWithText("Budget", substring = true).assertDoesNotExist()
        compose.onNodeWithTag("budget-gauge").assertDoesNotExist()
    }

    @Test fun withoutUnitBudgetsTheTeamsKnownSpendIsAddedAndAnUnreadTeamIsNamedWithARetry() {
        show("product", spend("product" to teamBudget(10.0), "studio" to teamBudget(5.4), "app" to teamBudget(9.0, partial = true), missing = listOf("web")), noUnits)
        compose.onNodeWithTag("budget-spent").assertTextEquals("$15")
        compose.onNodeWithText("The amount spent by App and Web could not be read here.").assertExists()
        compose.onNodeWithText("Only the amounts that could be read are shown.").assertExists()
        compose.onAllNodesWithTag("budget-retry")[0].performClick()
        assertEquals(1, retries)
    }

    @Test fun differentWeeksAreNamedWithNoTotalAndNoBreakdown() {
        show("product", spend("product" to teamBudget(10.0), "app" to teamBudget(3.0), "web" to teamBudget(2.0),
            "studio" to teamBudget(5.0, "2026-12-07")), noUnits)
        compose.onNodeWithText("Studio answered for a different week, so their amounts are not added to the total.").assertExists()
        compose.onNodeWithTag("budget-spent").assertDoesNotExist()
        compose.onNodeWithText("The amount spent is not known yet.").assertDoesNotExist()
        compose.onNodeWithTag("budget-breakdown").assertDoesNotExist()
    }

    @Test fun theAllocationSharesTheUnitsBudgetAndNamesAnUnsetChild() {
        show("product", refused, units(row("product", 604.5, 1000, given = 500), row("dev", 1.0, 500), row("studio", 1.0),
            row("app", 1.0), row("web", 1.0)))
        compose.onNodeWithTag("budget-weekly").assertDoesNotExist()
        compose.onNodeWithText("Of this unit's weekly budget of $1,000, $500 is given to the units below. $500 is left. " +
            "The % at the right is the share of this unit's budget.").assertExists()
        compose.onNodeWithTag("budget-allocation-dev").onChildren().filterToOne(hasText("50%")).assertExists()
        compose.onNodeWithTag("budget-allocation-studio").onChildren().filterToOne(hasText("Not set")).assertExists()
        compose.onNodeWithTag("budget-over-allocation").assertDoesNotExist()
    }

    @Test fun moreGivenThanTheBudgetIsToldWithoutBlockingAnything() {
        show("dev", refused, units(row("dev", 1.0, 500, given = 600), row("app", 1.0, 200), row("web", 1.0, 400)))
        compose.onNodeWithTag("budget-over-allocation").assertExists()
        compose.onNodeWithText("The units below have $600 in total; this unit's budget is $500.").assertExists()
        // Under the summary gauge's end, which is past the budget's line; the rows have no scale of their own.
        compose.onAllNodesWithText("Total given $600").assertCountEquals(1)
        compose.onAllNodesWithText("This unit’s budget $500 (100%)").assertCountEquals(1)
    }

    @Test fun aBarWhoseBudgetLineIsAtItsEndSaysTheBudgetOnceAndOverBudgetBothEndsStay() {
        show("dev", spend("app" to teamBudget(1.0)), units(row("dev", 430.25, 500, given = 400), row("app", 1.0, 200), row("web", 1.0, 200)))
        compose.onAllNodesWithText("Budget $500 (100%)").assertCountEquals(1)
        compose.onAllNodesWithText("This unit’s budget $500 (100%)").assertCountEquals(1)
        // Each bar keeps its 0 at the left end.
        inPart("budget-weekly", hasText("$0")).assertCountEquals(1)
        inPart("budget-allocation", hasText("$0")).assertCountEquals(1)
        compose.onAllNodesWithText("Spent", substring = true).assertCountEquals(0)
        compose.onAllNodesWithText("Total given", substring = true).assertCountEquals(0)
    }

    @Test fun overBudgetTheBarNamesItsLineAboveAndWhatWasSpentAtItsEnd() {
        show("dev", spend("app" to teamBudget(1.0)), units(row("dev", 600.4, 500, BudgetState.OVER), row("app", 1.0), row("web", 1.0)))
        compose.onAllNodesWithText("Budget $500 (100%)").assertCountEquals(1)
        compose.onAllNodesWithText("Spent $600.4").assertCountEquals(1)
    }

    @Test fun withNoBudgetTheRowsScaleNamesWhatWasGiven() {
        show("dev", refused, units(row("dev", 1.0, given = 300), row("app", 1.0, 200), row("web", 1.0, 100)))
        compose.onAllNodesWithText("Total given $300").assertCountEquals(1)
        inPart("budget-allocation", hasText("$0")).assertCountEquals(1)
    }

    @Test fun anAllocationTheNodeLeftARowOutOfIsAFailedReadWithARetry() {
        show("dev", refused, units(row("dev", 1.0, 500), row("app", 1.0)))
        compose.onNodeWithTag("budget-allocation").onChildren().filterToOne(hasTestTag("budget-failed")).assertExists()
        compose.onNodeWithText("$", substring = true).assertDoesNotExist()
    }

    @Test fun theBreakdownIsEachChildsShareOfWhatTheUnitSpent() {
        show("product", spend("product" to teamBudget(10.0), "app" to teamBudget(20.0), "web" to teamBudget(10.0), "studio" to teamBudget(0.0)), noUnits)
        compose.onNodeWithTag("budget-breakdown-product").onChildren().filterToOne(hasText("This unit itself")).assertExists()
        compose.onNodeWithTag("budget-breakdown-dev").onChildren().filterToOne(hasText("75%")).assertExists()
        compose.onNodeWithTag("budget-breakdown-studio").onChildren().filterToOne(hasText("0%")).assertExists()
        compose.onNodeWithText("Total $40 (100%)").assertExists()
    }

    @Test fun whileTheNodeIsAskedNoNumberIsDrawn() {
        show("product", Reading.Loading, Reading.Loading)
        compose.onAllNodesWithTag("budget-loading").assertCountEquals(2)
        compose.onNodeWithText("$", substring = true).assertDoesNotExist()
        compose.onNodeWithText("%", substring = true).assertDoesNotExist()
    }

    @Test fun aFailedPartSaysSoAndTheOthersStay() {
        show("product", Reading.Unreadable(emptyList()), Reading.Complete(BudgetRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithTag("budget-weekly").onChildren().filterToOne(hasTestTag("budget-failed")).assertExists()
        compose.onNodeWithTag("budget-allocation").onChildren().filterToOne(hasTestTag("budget-failed")).assertExists()
        compose.onNodeWithTag("budget-breakdown").assertDoesNotExist()
        compose.onAllNodesWithText("$", substring = true).assertCountEquals(0)
        // The page itself was read: each part says that it, under its own heading, could not be read.
        compose.onAllNodesWithText("Could not be read.").assertCountEquals(2)
        compose.onNodeWithText("This page could not be loaded.").assertDoesNotExist()
    }

    @Test fun aRefusedSpendLeavesTheAllocationAndAnUnreadTeamKeepsTheOthers() {
        show("dev", Reading.Partial(TeamSpend.Read(listOf(PartRead(team("app"), teamBudget(3.0)))), emptyList()),
            units(row("dev", 1.0, 500), row("app", 1.0, 200), row("web", 1.0, 400)))
        compose.onNodeWithTag("budget-weekly").assertExists()
        compose.onNodeWithTag("budget-allocation").assertExists()
    }
}
