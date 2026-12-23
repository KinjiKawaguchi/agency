package agency.android.organization.member

import agency.android.organization.teamViewOf
import agency.android.client.node.Failure
import agency.android.client.organization.ChartTeam
import agency.android.client.organization.state.ActivityPage
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.UnitStates
import agency.android.inbox.InboxTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset
import kotlin.coroutines.EmptyCoroutineContext
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What the viewer's own page says of the requests that wait for their answer, from the teams of the org. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MemberWaitingTest {
    @get:Rule val compose = createComposeRule()
    private val clock = Clock.fixed(Instant.parse("2026-12-08T12:00:00Z"), ZoneOffset.UTC)

    private class Team(val answers: Map<String, UnitRead<Int>>) : UnitStates {
        val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
        override fun view(org: String, team: String) = teamViewOf(waiting = { asked += "$org/$team"; answers.getValue(team) })
        override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
    }

    private val chart = memberChart().let { it.copy(units = it.units.map { unit -> unit.copy(team = ChartTeam("node")) }) }

    private fun show(team: Team?, member: String = "alice", shown: agency.android.client.organization.OrganizationChart = chart) = compose.setContent {
        InboxTheme { MemberPage(shown, member, "Product", false, {}, {}, team, EmptyCoroutineContext, clock) }
    }

    @Test fun theViewersPageSaysHowManyRequestsWaitInWhichTeamAsTheNodeCountsThem() {
        show(Team(mapOf("Product" to UnitRead.Ready(1), "App" to UnitRead.Ready(2))))
        compose.onNodeWithText("Requests for you").assertExists()
        compose.onNodeWithText("3 requests are waiting for your answer (1 in Product, 2 in App).").assertExists()
    }

    @Test fun oneRequestIsSaidInTheSingular() {
        show(Team(mapOf("Product" to UnitRead.Ready(0), "App" to UnitRead.Ready(1))))
        compose.onNodeWithText("1 request is waiting for your answer (1 in App).").assertExists()
    }

    @Test fun noRequestsIsSaidOnlyOnceEveryTeamHasAnswered() {
        show(Team(mapOf("Product" to UnitRead.Ready(0), "App" to UnitRead.Ready(0))))
        compose.onNodeWithText("No requests are waiting for your answer.").assertExists()
    }

    @Test fun aTeamThatCouldNotBeReadIsNamedAndWhatWasReadIsSaidByTeamNotAsAWhole() {
        show(Team(mapOf("Product" to UnitRead.Ready(1), "App" to UnitRead.Failed(Failure.TRANSPORT))))
        compose.onNodeWithText("Waiting for your answer: 1 in Product. App cannot be read yet, so what waits there is not known.").assertExists()
        compose.onNodeWithText("No requests are waiting for your answer.").assertDoesNotExist()
    }

    @Test fun whenNoTeamCouldBeReadNoneIsNotSaid() {
        show(Team(mapOf("Product" to UnitRead.Failed(Failure.TRANSPORT), "App" to UnitRead.Denied)))
        compose.onNodeWithText("Product and App cannot be read yet, so what waits there is not known.").assertExists()
        compose.onNodeWithText("No requests are waiting for your answer.").assertDoesNotExist()
    }

    @Test fun everyTeamOfTheOrgIsReadOnceWhenThePageOpensAndNoTeamWithoutANode() {
        val withoutNode = chart.copy(units = chart.units.map { if (it.id == "Product") it.copy(team = null) else it })
        val team = Team(mapOf("App" to UnitRead.Ready(1)))
        show(team, shown = withoutNode)
        compose.onNodeWithText("1 request is waiting for your answer (1 in App).").assertExists()
        assertEquals(listOf("acme/App"), team.asked)
    }

    @Test fun anOrgWithNoTeamNodeHasNothingWaitingAndReadsNothing() {
        val team = Team(emptyMap())
        show(team, shown = chart.copy(units = chart.units.map { it.copy(team = null) }))
        compose.onNodeWithText("No requests are waiting for your answer.").assertExists()
        assertEquals(emptyList<String>(), team.asked)
    }

    @Test fun anotherMembersPageHasNoSuchSectionAndReadsNoRequests() {
        val team = Team(mapOf("Product" to UnitRead.Ready(1), "App" to UnitRead.Ready(1)))
        show(team, member = "bob")
        compose.onNodeWithText("Requests for you").assertDoesNotExist()
        compose.waitForIdle()
        assertEquals(emptyList<String>(), team.asked)
    }

    @Test fun aTeamTheNodeRefusedIsNotAskedAgainAndTheOthersAre() {
        val team = Team(mapOf("Product" to UnitRead.Denied, "App" to UnitRead.Ready(1)))
        show(team)
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        assertEquals(1, team.asked.count { it == "acme/Product" })
        assertEquals(2, team.asked.count { it == "acme/App" })
    }

    @Test fun aSignInEndStopsTheReadsForGoodAlsoWhenThePageGoesToTheBackgroundAndComesBack() {
        val owner = object : LifecycleOwner {
            val registry = LifecycleRegistry(this)
            override val lifecycle: Lifecycle get() = registry
        }
        owner.registry.currentState = Lifecycle.State.RESUMED
        val team = Team(mapOf("Product" to UnitRead.Failed(Failure.NOT_ADMITTED), "App" to UnitRead.Ready(1)))
        compose.setContent {
            CompositionLocalProvider(LocalLifecycleOwner provides owner) {
                InboxTheme { MemberPage(chart, "alice", "Product", false, {}, {}, team, EmptyCoroutineContext, clock) }
            }
        }
        compose.waitForIdle()
        assertEquals(2, team.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.waitForIdle()
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitForIdle()
        assertEquals(2, team.asked.size)
    }

    private fun showWithAWayToTheInbox(team: Team, open: () -> Unit) = compose.setContent {
        InboxTheme { MemberPage(chart, "alice", "Product", false, {}, {}, team, EmptyCoroutineContext, clock, onOpenInbox = open) }
    }

    @Test fun whatWaitsHasAWayToTheInbox() {
        var opened = 0
        showWithAWayToTheInbox(Team(mapOf("Product" to UnitRead.Ready(0), "App" to UnitRead.Ready(1)))) { opened++ }
        compose.onNodeWithText("See them in the Inbox").performScrollTo().performClick()
        assertEquals(1, opened)
    }

    @Test fun whereNoneIsKnownToWaitThereIsNoWayToTheInbox() {
        showWithAWayToTheInbox(Team(mapOf("Product" to UnitRead.Ready(0), "App" to UnitRead.Failed(Failure.TRANSPORT)))) {}
        compose.onNodeWithText("Requests for you").assertExists()
        compose.onNodeWithText("See them in the Inbox").assertDoesNotExist()
    }

    @Test fun aPageWithoutReadsHasNoSuchSection() {
        show(null)
        compose.onNodeWithText("Requests for you").assertDoesNotExist()
    }
}
