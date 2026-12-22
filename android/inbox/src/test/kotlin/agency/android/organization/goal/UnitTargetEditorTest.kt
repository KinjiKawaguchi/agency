package agency.android.organization.goal

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.node.Failure
import agency.android.client.organization.*
import agency.android.client.organization.targets.*
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * The owner's change of a unit's targets on the 目標 tab: offered only once the node has answered as the owner of the root, sent as one request, and shown as waiting for the root key, never
 * as made.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitTargetEditorTest {
    @get:Rule val compose = createComposeRule()

    private class FakeTargets(var read: TargetChangesRead, var answer: OrgChangeWrite = OrgChangeWrite.Held("h")) : UnitTargetChanges {
        val sent = mutableListOf<String>()
        override fun read(org: String, unit: String): TargetChangesRead = read
        override fun set(org: String, unit: String, kpi: String, value: String, by: String): OrgChangeWrite { sent += "set $org/$unit $kpi $value $by"; return answer }
        override fun clear(org: String, unit: String, kpi: String): OrgChangeWrite { sent += "clear $org/$unit $kpi"; return answer }
    }

    private var stale = 0

    private fun show(source: UnitTargetChanges?, unit: String = "dev", chart: OrganizationChart = goalChart()) = compose.setContent {
        InboxTheme {
            val controls = rememberTargetControls(source, chart.org, unit, isShown = true, EmptyCoroutineContext) { stale++ }
            UnitGoalPanel(chart, unit, targets = controls)
        }
    }

    private fun ready(vararg held: HeldTargetChange) = TargetChangesRead.Ready(listOf(revenue, activation, response), held.toList())

    @Test fun nothingIsOfferedWithoutASourceOrWhereTheNodeSaysNo() {
        show(FakeTargets(TargetChangesRead.Denied))
        compose.onNodeWithTag("target-new").assertDoesNotExist()
        compose.onNodeWithTag("target-edit-activation").assertDoesNotExist()
        compose.onNodeWithText("Target 45%, by Jan 31, 2027").assertExists()
    }

    @Test fun aFailedFirstReadOffersNothing() {
        show(FakeTargets(TargetChangesRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithTag("target-new").assertDoesNotExist()
        compose.onNodeWithTag("target-edit-activation").assertDoesNotExist()
    }

    @Test fun theOwnerCanSetATargetForAKpiTheUnitHasNoneForAndEditItsOwn() {
        val source = FakeTargets(ready())
        show(source)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-new").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-edit-activation").assertIsEnabled()
        compose.onNodeWithTag("target-edit-revenue").assertDoesNotExist()
        compose.onNodeWithTag("target-new").performClick()
        compose.onNodeWithTag("target-kpi-revenue").assertExists()
        compose.onNodeWithTag("target-kpi-response").assertExists()
        compose.onNodeWithTag("target-kpi-activation").assertDoesNotExist()
    }

    @Test fun aSetIsSentOnlyOnceTheValueAndTheDayAreInTheirFormAndAHeldAnswerShowsAsWaiting() {
        val source = FakeTargets(ready())
        show(source)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-new").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-new").performClick()
        compose.onNodeWithTag("target-kpi-revenue").performClick()
        compose.onNodeWithTag("target-send").assertIsNotEnabled()
        compose.onNodeWithTag("target-value").performTextInput("41.50")
        compose.onNodeWithText("Write 41.5, not 41.50.").assertExists()
        compose.onNodeWithTag("target-value").performTextClearance()
        compose.onNodeWithTag("target-value").performTextInput("1500000")
        compose.onNodeWithTag("target-day").performTextInput("2027-02-30")
        compose.onNodeWithText("Choose a date").assertExists()
        compose.onNodeWithTag("target-send").assertIsNotEnabled()
        compose.onNodeWithTag("target-day").performTextClearance()
        compose.onNodeWithTag("target-day").performTextInput("2027-06-30")
        compose.onNodeWithTag("target-send").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-sheet").fetchSemanticsNodes().isEmpty() }
        assertEquals(listOf("set acme/dev revenue 1500000 2027-06-30"), source.sent)
        compose.onNodeWithTag("target-held-revenue").assertTextContains("waits for the root key's signature", substring = true)
        compose.onNodeWithTag("target-held-revenue").assertTextContains("Until it is signed, this unit has no target for this KPI.", substring = true)
        compose.onNodeWithTag("target-new").assertExists()
    }

    @Test fun anOwnTargetThatIsNotChangedIsNotSentAndOneThatIsTakenOutIsAClear() {
        val source = FakeTargets(ready())
        show(source)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-edit-activation").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-edit-activation").performClick()
        compose.onNodeWithTag("target-send").assertIsNotEnabled()
        compose.onNodeWithTag("target-remove").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-sheet").fetchSemanticsNodes().isEmpty() }
        assertEquals(listOf("clear acme/dev activation"), source.sent)
        compose.onNodeWithTag("target-held-activation").assertTextContains("Taking the target for Activation off waits", substring = true)
        compose.onNodeWithTag("target-held-activation").assertTextContains("Until it is signed, the target stays 45%.", substring = true)
        compose.onNodeWithTag("target-edit-activation").assertIsNotEnabled()
    }

    @Test fun whatTheNodeHoldsIsShownAndItsKpiIsNotOfferedAgain() {
        show(FakeTargets(ready(HeldTargetChange("h1", "response", false, "30", "2027-01-31"))))
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-held-response").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-held-response").assertTextContains("A change of the target for Time to answer to ", substring = true)
        compose.onNodeWithTag("target-new").performClick()
        compose.onNodeWithTag("target-kpi-response").assertDoesNotExist()
        compose.onNodeWithTag("target-kpi-revenue").assertExists()
    }

    @Test fun aRefusalIsSaidInTheSheetAndNothingIsShownAsWaiting() {
        val source = FakeTargets(ready(), OrgChangeWrite.Refused(409, "unit dev has that target already"))
        show(source)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-edit-activation").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-edit-activation").performClick()
        compose.onNodeWithTag("target-value").performTextClearance()
        compose.onNodeWithTag("target-value").performTextInput("46")
        compose.onNodeWithTag("target-send").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-outcome").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-outcome").assertTextEquals("The target was not changed. The node did not accept it: “unit dev has that target already”")
        compose.onNodeWithTag("target-held-activation").assertDoesNotExist()
        source.answer = OrgChangeWrite.NotKnown
        compose.onNodeWithTag("target-send").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithText("It is not known whether this took effect.").fetchSemanticsNodes().isNotEmpty() }
    }

    @Test fun aTargetInSecondsIsWrittenAsADurationAndSentAsSecondsAndAnythingElseIsSaidHowItIsWritten() {
        val source = FakeTargets(ready())
        show(source)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-new").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-new").performClick()
        compose.onNodeWithTag("target-kpi-response").performClick()
        compose.onNodeWithText("such as 2d, 1.5h, 45m").assertExists()
        compose.onNodeWithTag("target-value").performTextInput("5400")
        compose.onNodeWithText("Write days, hours and minutes, such as 2d, 1.5h, 1h 30m or 45m.").assertExists()
        compose.onNodeWithText("such as 2d, 1.5h, 45m").assertDoesNotExist()
        compose.onNodeWithTag("target-day").performTextInput("2027-06-30")
        compose.onNodeWithTag("target-send").assertIsNotEnabled()
        compose.onNodeWithTag("target-value").performTextClearance()
        compose.onNodeWithTag("target-value").performTextInput("1h ")
        compose.onNodeWithTag("target-value").performTextInput("30m")
        compose.onNodeWithTag("target-value").assertTextContains("1h 30m")
        compose.onNodeWithTag("target-send").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-sheet").fetchSemanticsNodes().isEmpty() }
        assertEquals(listOf("set acme/dev response 5400 2027-06-30"), source.sent)
    }

    @Test fun anOwnTargetInSecondsOpensWithTheCardsTextAndSendsTheExactSecondsWhenOnlyTheDayChanges() {
        val source = FakeTargets(ready())
        val chart = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(unit("dev", "Dev", null, ChartTarget("response", "171000", "2027-01-31"))), emptyList(), listOf(revenue, activation, response))
        show(source, chart = chart)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-edit-response").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-edit-response").performClick()
        compose.onNodeWithTag("target-value").assertTextContains("48h")
        compose.onNodeWithTag("target-send").assertIsNotEnabled()
        compose.onNodeWithTag("target-day").performTextClearance()
        compose.onNodeWithTag("target-day").performTextInput("2027-02-01")
        compose.onNodeWithTag("target-send").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-sheet").fetchSemanticsNodes().isEmpty() }
        assertEquals(listOf("set acme/dev response 171000 2027-02-01"), source.sent)
    }

    @Test fun aChangeSignedAtOnceReadsTheChartAgain() {
        val source = FakeTargets(ready(), OrgChangeWrite.Changed(5))
        show(source)
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-edit-activation").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("target-edit-activation").performClick()
        compose.onNodeWithTag("target-remove").performClick()
        compose.waitUntil(5_000) { compose.onAllNodesWithTag("target-sheet").fetchSemanticsNodes().isEmpty() }
        assertEquals(1, stale)
        compose.onNodeWithTag("target-held-activation").assertDoesNotExist()
    }
}
