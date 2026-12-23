package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.targets.*
import agency.android.inbox.InboxTheme
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The 目標 tab draws only what the chart carries: each KPI's own target, the one above as a reference, and nothing it was not given. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitGoalPanelTest {
    @get:Rule val compose = createComposeRule()
    private fun show(chart: OrganizationChart, unit: String) = compose.setContent { InboxTheme { UnitGoalPanel(chart, unit) } }

    /** The tab as the owner sees it once the node answered that the definition lists [kpis]. */
    private fun showOwner(chart: OrganizationChart, unit: String, kpis: List<ChartKpi>) = compose.setContent {
        val scope = rememberCoroutineScope()
        val controls = TargetControls(TargetChangesRead.Ready(kpis, emptyList()), null,
            TargetActions(NeverAsked, "acme", unit, scope, EmptyCoroutineContext) { _, _ -> })
        InboxTheme { UnitGoalPanel(chart, unit, targets = controls) }
    }

    private object NeverAsked : UnitTargetChanges {
        override fun read(org: String, unit: String) = TargetChangesRead.Denied
        override fun set(org: String, unit: String, kpi: String, value: String, by: String) = OrgChangeWrite.NotKnown
        override fun clear(org: String, unit: String, kpi: String) = OrgChangeWrite.NotKnown
    }

    /** The chart of an org no unit of which has a target: it lists no KPI, whatever the definition lists. */
    private fun untargeted() = goalChart().copy(kpis = emptyList(), units = goalChart().units.map { it.copy(targets = emptyList()) })

    @Test fun eachKpiShowsTheUnitsOwnTargetInItsUnitWithItsDeadline() {
        show(goalChart(), "product")
        compose.onNodeWithText("Revenue").assertExists()
        compose.onNodeWithText("1,200,000, by Mar 31, 2027", substring = true).assertExists()
        compose.onNodeWithText("Target 41.5%, by Mar 31, 2027").assertExists()
        compose.onNodeWithTag("goal-about-above").assertDoesNotExist()
    }

    @Test fun aKpiOnlyAUnitAboveHasATargetForSaysSoAndShowsThatTargetAsAReference() {
        show(goalChart(), "dev")
        compose.onNodeWithText("This unit has no target for this KPI.").assertExists()
        compose.onNodeWithTag("goal-above-revenue").assertTextContains("Upper unit (Product): target ", substring = true)
        compose.onNodeWithTag("goal-above-revenue").assertTextContains("1,200,000, by Mar 31, 2027", substring = true)
        compose.onNodeWithText("Target 45%, by Jan 31, 2027").assertExists()
        compose.onNodeWithTag("goal-above-activation").assertTextEquals("Upper unit (Product): target 41.5%, by Mar 31, 2027")
        compose.onNodeWithTag("goal-about-above").assertTextEquals("A target of an upper unit is shown as a reference. A unit does not inherit it.")
    }

    @Test fun theReferenceIsTheNearestTargetAboveNotTheTopOne() {
        show(goalChart(), "app")
        compose.onNodeWithTag("goal-above-activation").assertTextEquals("Upper unit (Dev): target 45%, by Jan 31, 2027")
        compose.onNodeWithText("Target 45%, by Jan 31, 2027").assertDoesNotExist()
    }

    @Test fun aUnitWithNoTargetAboveOrBelowSaysItHasNone() {
        show(goalChart(), "lab")
        compose.onNodeWithTag("goal-empty").assertExists()
        compose.onNodeWithText("This unit has no targets yet").assertExists()
        compose.onNodeWithTag("goal-revenue").assertDoesNotExist()
    }

    @Test fun anOrgWithNoKpiSaysSoToTheOwnerAndDrawsNoNumber() {
        showOwner(untargeted(), "product", emptyList())
        compose.onNodeWithText("This unit has no targets yet").assertExists()
        compose.onNodeWithTag("goal-revenue").assertDoesNotExist()
        compose.onNodeWithText("This org has no KPI yet.", substring = true).assertExists()
        compose.onNodeWithText("A target is set for each KPI the org shares").assertExists()
        compose.onNodeWithTag("goal-below-dev").assertDoesNotExist()
    }

    @Test fun anOrgWithKpisAndNoTargetIsNotToldItHasNoKpi() {
        showOwner(untargeted(), "product", goalChart().kpis)
        compose.onNodeWithTag("goal-empty").assertExists()
        compose.onNodeWithTag("goal-no-kpi").assertDoesNotExist()
        compose.onNodeWithTag("target-new").assertExists()
        compose.onNodeWithTag("goal-below-dev").assertTextContains("None")
    }

    @Test fun aChartWithNoKpiAloneDoesNotSayTheOrgHasNone() {
        show(untargeted(), "product")
        compose.onNodeWithTag("goal-empty").assertExists()
        compose.onNodeWithTag("goal-no-kpi").assertDoesNotExist()
    }

    @Test fun eachUnitBelowSaysHowManyTargetsItHasAndOpens() {
        var opened = emptyList<String>()
        compose.setContent { InboxTheme { UnitGoalPanel(goalChart(), "product", onOpenBelow = { opened = opened + it }) } }
        compose.onNodeWithText("Targets of the units below").assertExists()
        compose.onNodeWithTag("goal-below-dev").assertTextContains("1 target")
        compose.onNodeWithTag("goal-below-studio").assertTextContains("1 target")
        // Only the units directly below: App is in Dev, Lab is beside Product.
        compose.onNodeWithTag("goal-below-app").assertDoesNotExist()
        compose.onNodeWithTag("goal-below-lab").assertDoesNotExist()
        compose.onNodeWithTag("goal-below-dev").performClick()
        compose.runOnIdle { assertEquals(listOf("dev"), opened) }
    }

    @Test fun aUnitBelowWithNoneOrSeveralTargetsSaysSo() {
        show(goalChart(), "dev")
        compose.onNodeWithTag("goal-below-app").assertTextContains("None")
        val units = goalChart().units.map { if (it.id == "app") it.copy(targets = goalChart().units.first().targets) else it }
        assertEquals(listOf(2), unitsBelowOf(goalChart().copy(units = units), "dev").map { it.targets })
    }

    @Test fun aUnitWithNoneBelowHasNoSuchList() {
        show(goalChart(), "lab")
        compose.onNodeWithText("Targets of the units below").assertDoesNotExist()
    }
}
