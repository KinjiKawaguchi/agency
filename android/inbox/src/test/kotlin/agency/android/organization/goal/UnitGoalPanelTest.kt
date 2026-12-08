package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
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

    @Test fun aChartWithNoKpisSaysNoneAndDrawsNoNumber() {
        show(goalChart().copy(kpis = emptyList(), units = goalChart().units.map { it.copy(targets = emptyList()) }), "product")
        compose.onNodeWithText("This unit has no targets yet").assertExists()
        compose.onNodeWithTag("goal-revenue").assertDoesNotExist()
    }
}
