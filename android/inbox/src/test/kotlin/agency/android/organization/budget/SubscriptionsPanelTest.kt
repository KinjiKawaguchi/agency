package agency.android.organization.budget

import agency.android.client.node.Failure
import agency.android.client.organization.budget.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #2836: each node of the unit says what its funding is, the home node first, and nothing stands in for a node not read. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class SubscriptionsPanelTest {
    @get:Rule val compose = createComposeRule()
    private val chart = fundingChart()
    private val refused = Reading.Complete(TeamSpend.Refused)
    private val denied = Reading.Complete(BudgetRead.Denied)
    private var retries = 0

    private fun show(unit: String, funding: FundingReading, spend: SpendReading = refused) = compose.setContent {
        InboxTheme { UnitBudgetPanel(chart, unit, BudgetReadings(spend, denied, funding), FUNDING_NOW) { retries++ } }
    }
    private fun ready(answer: BudgetFunding = sampleFunding()) = Reading.Complete(BudgetRead.Ready(answer))
    private fun node(label: String) = compose.onNodeWithTag("budget-node-$label", useUnmergedTree = true)
    private fun inNode(label: String, matcher: SemanticsMatcher) =
        compose.onAllNodes(hasAnyAncestor(hasTestTag("budget-node-$label")) and matcher, useUnmergedTree = true)

    @Test fun everyNodeOfTheUnitIsShownByItsStateTheHomeNodeFirst() {
        show("product", ready())
        val tops = listOf("home", "bob", "carol", "dave", "erin").map { node(it).fetchSemanticsNode().positionInRoot.y }
        assertEquals(tops.sorted(), tops)
        node("frank").assertDoesNotExist()
        inNode("home", hasText("This node")).assertCountEquals(1)
        inNode("home", hasText("Home")).assertCountEquals(1)
        inNode("bob", hasText("Readable (usage and reset only)")).assertCountEquals(1)
        inNode("carol", hasText("Not readable")).assertCountEquals(1)
        inNode("carol", hasText("Could not be read.")).assertCountEquals(1)
        inNode("dave", hasText("This node is set not to show its usage.")).assertCountEquals(1)
        inNode("erin", hasText("0.6.0 cannot share its subscriptions.")).assertCountEquals(1)
    }

    @Test fun onlyTheHomeNodesCardHasTheLineAndTimeLeftAndOnlySubscriptionsAreDrawn() {
        show("product", ready())
        inNode("home", hasText("Threshold 80%")).assertCountEquals(1)
        inNode("home", hasText("left)", substring = true)).assertCountEquals(1)
        inNode("home", hasText("Expected to reach 80% at", substring = true)).assertCountEquals(1)
        inNode("bob", hasText("Threshold", substring = true)).assertCountEquals(0)
        inNode("bob", hasText("left)", substring = true)).assertCountEquals(0)
        inNode("bob", hasText("Resets", substring = true)).assertCountEquals(1)
        compose.onNodeWithTag("budget-source-key").assertDoesNotExist()
        compose.onNodeWithText("Five-hour window").assertDoesNotExist()
    }

    @Test fun bothCardsOfOneAccountSaySo() {
        show("product", ready())
        inNode("home", hasText("Same as Team Max on bob")).assertCountEquals(1)
        inNode("bob", hasText("Same as Max on home")).assertCountEquals(1)
    }

    @Test fun aNodeNotReachedOffersToReadAgainAndIsNeverAnEmptyCard() {
        show("web", ready())
        inNode("carol", hasTestTag("budget-retry")).onFirst().performClick()
        assertEquals(1, retries)
        inNode("carol", hasTestTag("budget-source-max")).assertCountEquals(0)
        compose.onNodeWithText("%", substring = true).assertDoesNotExist()
    }

    @Test fun aReadNodeWithNoSubscriptionsSaysSo() {
        val funding = sampleFunding().let { it.copy(nodes = it.nodes.map { node ->
            if (node.label == "bob") node.copy(state = NodeFundingState.Read(emptyList())) else node }) }
        show("app", ready(funding))
        inNode("bob", hasText("This node has no subscriptions to show.")).assertCountEquals(1)
    }

    @Test fun aReadingFromBeforeTheResetSaysSoAndTellsNoPace() {
        val funding = sampleFunding().let { it.copy(nodes = it.nodes.map { node ->
            if (node.label != "bob") node else node.copy(state = NodeFundingState.Read(listOf(FundingSource("team-max", "Team Max",
                FundingKind.SUBSCRIPTION, listOf(UsageWindow(WindowName.SEVEN_DAY, 40, "2026-11-24T11:00:00Z",
                    WindowForecast(91, ForecastStatus.ON_PACE, null, true))), null, emptyList())))) }) }
        show("app", ready(funding))
        inNode("bob", hasText("Weekly window: the last reading is from before the reset, so there is no forecast yet.")).assertCountEquals(1)
        inNode("bob", hasText("Resets", substring = true)).assertCountEquals(0)
        inNode("bob", hasTestTag("budget-pace")).assertCountEquals(0)
    }

    @Test fun aUnitWhoseNodesAreNotListedSaysTheyCouldNotBeRead() {
        show("product", ready(sampleFunding().copy(nodes = sampleFunding().nodes.takeLast(1))))
        compose.onNodeWithText("This node’s subscriptions could not be read.").assertExists()
    }

    @Test fun loadingFailedRefusedAndNoSpendAreTheWebs() {
        show("product", Reading.Loading)
        compose.onNodeWithTag("budget-subscriptions").onChildren().filterToOne(hasTestTag("budget-loading")).assertExists()
    }

    @Test fun aFailedReadSaysSoUnderItsHeading() {
        show("product", Reading.Complete(BudgetRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithTag("budget-subscriptions").onChildren().filterToOne(hasTestTag("budget-failed")).assertExists()
    }

    @Test fun aRefusedReadLeavesTheSectionOut() {
        show("product", denied)
        compose.onNodeWithTag("budget-subscriptions").assertDoesNotExist()
    }

    @Test fun aUnitKnownToHaveSpentNothingHasNoSubscriptionsSection() {
        val nothing = spendReadingOf(listOf(chart.units.first { it.id == "app" } to BudgetRead.Ready(teamBudget(0.0))))
        show("app", ready(), nothing)
        compose.onNodeWithTag("budget-subscriptions").assertDoesNotExist()
    }
}
