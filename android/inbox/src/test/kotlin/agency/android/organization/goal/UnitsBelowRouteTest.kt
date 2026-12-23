package agency.android.organization.goal

import agency.android.client.organization.*
import agency.android.client.organization.state.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import agency.android.organization.*
import agency.android.organization.state.OrganizationBrowser
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A unit opened from the list of the units below is opened on its targets; one opened from the tree is opened on its state. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitsBelowRouteTest {
    @get:Rule val compose = createComposeRule()
    private val states = object : UnitStates {
        override fun view(org: String, team: String) = UnitRead.Denied
        override fun activity(org: String, team: String, since: String) = UnitRead.Denied
    }
    private val tree = Reading.Complete(listOf(OrganizationBranch(OrganizationRef("acme", "Acme"),
        Reading.Complete(ChartRead.Ready(goalChart())))))

    private fun targetsTab() = compose.onNode(hasText("Targets") and hasClickAction())

    @Test fun aUnitBelowOpensOnItsTargets() {
        compose.setContent { InboxTheme { OrganizationBrowser(tree, {}, UnitPageReads(states), EmptyCoroutineContext) } }
        compose.onNodeWithText("Product").performClick()
        targetsTab().assertIsNotSelected()
        targetsTab().performClick()
        compose.onNodeWithTag("goal-below-dev").performScrollTo().performClick()

        targetsTab().assertIsSelected()
        compose.onNodeWithText("Target 45%, by Jan 31, 2027").assertExists()
        compose.onNodeWithTag("goal-below-app").assertExists()
    }
}
