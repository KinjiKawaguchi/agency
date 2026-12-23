package agency.android.organization.goal

import agency.android.client.node.Failure
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.kpis.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The owner's new KPI: offered only once the node has answered as the owner of the root, sent as one request, and shown as waiting for the root key, never as added. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class KpiAddTest {
    @get:Rule val compose = createComposeRule()

    private class FakeKpis(var read: HeldKpisRead = HeldKpisRead.Ready(emptyList()), var answer: OrgChangeWrite = OrgChangeWrite.Held("h")) : OrgKpiAdds {
        val sent = mutableListOf<Pair<String, NewKpi>>()
        override fun held(org: String): HeldKpisRead = read
        override fun add(org: String, kpi: NewKpi): OrgChangeWrite { sent += org to kpi; return answer }
    }

    private var added = 0

    private fun show(source: OrgKpiAdds?) = compose.setContent {
        InboxTheme {
            val controls = rememberKpiAddControls(source, "acme", isShown = true, EmptyCoroutineContext) { added++ }
            Column(Modifier.verticalScroll(rememberScrollState())) { controls?.let { AddKpi(it, OrganizationWords.forLanguage("en")) } }
        }
    }

    private fun exists(tag: String) = compose.onAllNodesWithTag(tag).fetchSemanticsNodes().isNotEmpty()

    private fun open() {
        compose.waitUntil(5_000) { exists("kpi-add") }
        compose.onNodeWithTag("kpi-add").performClick()
    }

    @Test fun nothingIsOfferedWithoutASource() {
        show(null)
        compose.onNodeWithTag("kpi-add").assertDoesNotExist()
    }

    @Test fun nothingIsOfferedWhereTheNodeSaysNo() {
        show(FakeKpis(HeldKpisRead.Denied))
        compose.onNodeWithTag("kpi-add").assertDoesNotExist()
    }

    @Test fun aFailedFirstReadOffersNothing() {
        show(FakeKpis(HeldKpisRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithTag("kpi-add").assertDoesNotExist()
    }

    @Test fun whatTheSheetSaysIsSentAndAHeldAnswerShowsAsWaiting() {
        val source = FakeKpis()
        show(source)
        open()
        compose.onNodeWithTag("kpi-send").assertIsNotEnabled()
        compose.onNodeWithTag("kpi-name").performTextInput("  Sign-ups ")
        compose.onNodeWithTag("kpi-unit-count").performScrollTo().performClick()
        compose.onNodeWithTag("kpi-higher-false").performScrollTo().performClick()
        compose.onNodeWithTag("kpi-send").performScrollTo().performClick()
        compose.waitUntil(5_000) { !exists("kpi-sheet") }
        assertEquals(listOf("acme" to NewKpi("Sign-ups", NewKpiUnit.COUNT, isHigherBetter = false)), source.sent)
        compose.onNodeWithTag("kpi-held").assertTextContains("Adding the KPI “Sign-ups” waits for the root key's signature.", substring = true)
        assertEquals("a held change is not one made", 0, added)
    }

    @Test fun theSheetOpensOnPercentAndHigher() {
        val source = FakeKpis()
        show(source)
        open()
        compose.onNodeWithTag("kpi-unit-percent").assertIsSelected()
        compose.onNodeWithTag("kpi-higher-true").assertIsSelected()
        compose.onNodeWithTag("kpi-name").performTextInput("Activation")
        compose.onNodeWithTag("kpi-send").performScrollTo().performClick()
        compose.waitUntil(5_000) { source.sent.isNotEmpty() }
        assertEquals(NewKpi("Activation", NewKpiUnit.PERCENT, isHigherBetter = true), source.sent.single().second)
    }

    @Test fun aNameOfSpacesIsNotSentAndOneOverTheLimitIsNotTaken() {
        show(FakeKpis())
        open()
        compose.onNodeWithTag("kpi-name").performTextInput("   ")
        compose.onNodeWithTag("kpi-send").assertIsNotEnabled()
        compose.onNodeWithTag("kpi-name").performTextClearance()
        compose.onNodeWithTag("kpi-name").performTextInput("a".repeat(80))
        compose.onNodeWithTag("kpi-name").performTextInput("b")
        compose.onNodeWithText("a".repeat(80)).assertExists()
    }

    @Test fun aKpiSignedAtOnceClosesTheSheetAndTellsTheTab() {
        show(FakeKpis(answer = OrgChangeWrite.Changed(4)))
        open()
        compose.onNodeWithTag("kpi-name").performTextInput("Sign-ups")
        compose.onNodeWithTag("kpi-send").performScrollTo().performClick()
        compose.waitUntil(5_000) { !exists("kpi-sheet") }
        assertEquals(1, added)
        compose.onNodeWithTag("kpi-held").assertDoesNotExist()
    }

    @Test fun aRefusalIsSaidInTheSheetAndAForbiddenOneLocksIt() {
        val source = FakeKpis(answer = OrgChangeWrite.Refused(409, "KPI kpi-1 already exists"))
        show(source)
        open()
        compose.onNodeWithTag("kpi-name").performTextInput("Sign-ups")
        compose.onNodeWithTag("kpi-send").performScrollTo().performClick()
        compose.waitUntil(5_000) { exists("kpi-outcome") }
        compose.onNodeWithTag("kpi-outcome").assertTextContains("The KPI was not added.", substring = true)
        compose.onNodeWithTag("kpi-outcome").assertTextContains("KPI kpi-1 already exists", substring = true)
        compose.onNodeWithTag("kpi-send").assertIsEnabled()
        source.answer = OrgChangeWrite.Refused(403, "")
        compose.onNodeWithTag("kpi-send").performScrollTo().performClick()
        compose.waitUntil(5_000) { source.sent.size == 2 }
        compose.onNodeWithTag("kpi-send").assertIsNotEnabled()
    }

    @Test fun whatAlreadyWaitsIsShownByName() {
        show(FakeKpis(HeldKpisRead.Ready(listOf(HeldKpi("h1", "Revenue")))))
        compose.waitUntil(5_000) { exists("kpi-held") }
        compose.onNodeWithTag("kpi-held").assertTextContains("Adding the KPI “Revenue” waits", substring = true)
    }
}
