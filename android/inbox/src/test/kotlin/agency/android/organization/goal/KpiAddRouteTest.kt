package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.kpis.*
import agency.android.client.organization.state.*
import agency.android.client.organization.targets.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import agency.android.organization.state.OrganizationBrowser
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** From a unit's page: the first KPI of an org is added on the 目標 tab, and the tab follows what the definition then lists. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class KpiAddRouteTest {
    @get:Rule val compose = createComposeRule()
    private val states = object : UnitStates {
        override fun view(org: String, team: String) = UnitRead.Denied
        override fun activity(org: String, team: String, since: String) = UnitRead.Denied
    }
    private val untargeted = goalChart().copy(kpis = emptyList(), units = goalChart().units.map { it.copy(targets = emptyList()) })
    private val tree = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"),
        Reading.Complete(ChartRead.Ready(untargeted)))))

    private var listed = emptyList<ChartKpi>()
    private val sent = mutableListOf<NewKpi>()
    private val targets = object : UnitTargetChanges {
        override fun read(org: String, unit: String): TargetChangesRead = TargetChangesRead.Ready(listed, emptyList())
        override fun set(org: String, unit: String, kpi: String, value: String, by: String) = OrgChangeWrite.NotKnown
        override fun clear(org: String, unit: String, kpi: String) = OrgChangeWrite.NotKnown
    }
    private val adds = object : OrgKpiAdds {
        override fun held(org: String): HeldKpisRead = HeldKpisRead.Ready(emptyList())
        override fun add(org: String, kpi: NewKpi): OrgChangeWrite {
            sent += kpi
            listed = listOf(ChartKpi("kpi-1", kpi.label, KpiUnit.PERCENT, null))
            return OrgChangeWrite.Changed(3)
        }
    }

    private fun openTargets(page: UnitPageReads) {
        compose.setContent { InboxTheme { OrganizationBrowser(tree, {}, page, EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        compose.onNode(hasText("Targets") and hasClickAction()).performClick()
    }

    private fun exists(tag: String) = compose.onAllNodesWithTag(tag).fetchSemanticsNodes().isNotEmpty()

    @Test fun theOwnerOfAnOrgWithNoKpiAddsOneAndTheTabThenOffersATargetForIt() {
        openTargets(UnitPageReads(states, targets = targets, kpiAdds = adds))
        compose.waitUntil(5_000) { exists("kpi-add") }
        compose.onNodeWithTag("kpi-add").performScrollTo().performClick()
        compose.onNodeWithTag("kpi-name").performScrollTo().performTextInput("Sign-ups")
        compose.onNodeWithTag("kpi-send").performScrollTo().performClick()
        compose.waitUntil(5_000) { exists("target-new") }
        assertEquals(listOf(NewKpi("Sign-ups", NewKpiUnit.PERCENT, isHigherBetter = true)), sent)
        compose.onNodeWithTag("goal-no-kpi").assertDoesNotExist()
        compose.onNodeWithTag("kpi-add").assertDoesNotExist()
    }

    @Test fun anOrgThatListsAKpiOffersNoAdditionHere() {
        listed = listOf(ChartKpi("activation", "Activation", KpiUnit.PERCENT, null))
        openTargets(UnitPageReads(states, targets = targets, kpiAdds = adds))
        compose.waitUntil(5_000) { exists("target-new") }
        compose.onNodeWithTag("kpi-add").assertDoesNotExist()
    }

    @Test fun aNodeThatTakesNoNewKpiOffersNone() {
        openTargets(UnitPageReads(states, targets = targets))
        compose.waitUntil(5_000) { exists("goal-no-kpi") }
        compose.onNodeWithTag("kpi-add").assertDoesNotExist()
    }
}
