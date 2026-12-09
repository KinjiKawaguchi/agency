package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.state.ActivityPage
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.UnitStates
import agency.android.inbox.InboxTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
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

/** What an agent's page says it is doing now, read from its team while the page is shown. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MemberNowTest {
    @get:Rule val compose = createComposeRule()
    private val clock = Clock.fixed(Instant.parse("2026-12-08T12:00:00Z"), ZoneOffset.UTC)
    private val working = AgentState("builder", "builder-1", "working", "2026-12-08T11:00:00Z", "Reviewing the change")

    private class Team(var agents: UnitRead<List<AgentState>>, var activity: UnitRead<ActivityPage>,
        var people: UnitRead<List<AgentState>> = UnitRead.Denied) : UnitStates {
        val asked = mutableListOf<String>()
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?): UnitRead<List<AgentState>> { asked += "people $org/$team viewer=$viewer"; return people }
        override fun agents(org: String, team: String): UnitRead<List<AgentState>> { asked += "agents $org/$team"; return agents }
        override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> { asked += "activity $org/$team since $since"; return activity }
    }

    private fun page(events: List<UnitEvent> = emptyList()) = UnitRead.Ready(ActivityPage("2026-12-08T12:00:00Z", events, false, "2026-12-08T12:00:00Z"))

    private fun show(team: Team?, member: String = "builder") = compose.setContent {
        InboxTheme { MemberPage(memberChart(), member, "Product", false, {}, {}, team, EmptyCoroutineContext, clock) }
    }

    @Test fun anAgentsStateAndNoteAreTheTeamsAndTheEventsAreTheOnesUnderItsName() {
        val team = Team(UnitRead.Ready(listOf(working)), page(listOf(
            UnitEvent.Message("1", "2026-12-08T11:30:00Z", "builder-1", "boss", "Done with the review"),
            UnitEvent.Message("2", "2026-12-08T11:40:00Z", "boss", "reviewer", "Not for them"))))
        show(team)
        compose.onNodeWithText("What they are doing now").assertExists()
        compose.onNodeWithText("Agent · Working", substring = true).assertExists()
        compose.onNodeWithText("Reviewing the change").assertExists()
        compose.onNodeWithText("Recent activity").assertExists()
        compose.onNodeWithText("builder-1 → boss").assertExists()
        compose.onNodeWithText("boss → reviewer").assertDoesNotExist()
        compose.onNodeWithText("Nothing has happened in the last 6 hours.").assertDoesNotExist()
    }

    @Test fun theReadsAskTheOrgAndTheTeamOfTheAgentAndTheActivityStartsSixHoursBack() {
        val team = Team(UnitRead.Ready(listOf(working)), page())
        show(team)
        compose.waitForIdle()
        assertEquals("agents acme/App", team.asked.first { it.startsWith("agents") })
        assertEquals("activity acme/App since 2026-12-08T05:59:59Z", team.asked.first { it.startsWith("activity") })
    }

    @Test fun aTeamWithNothingForTheMemberInTheWindowSaysSoOnlyOnceItHasAnswered() {
        show(Team(UnitRead.Ready(listOf(working)), page()))
        compose.onNodeWithText("Nothing has happened in the last 6 hours.").assertExists()
    }

    @Test fun aTeamThatCannotBeReadIsNotSaidToHaveDoneNothing() {
        show(Team(UnitRead.Failed(Failure.TRANSPORT), UnitRead.Failed(Failure.TRANSPORT)))
        compose.onNodeWithText("The team could not be read, so the state is not known.").assertExists()
        compose.onNodeWithText("App could not be read, so what they did lately is not known.").assertExists()
        compose.onNodeWithText("Nothing has happened in the last 6 hours.").assertDoesNotExist()
        compose.onAllNodesWithText("Agent · ", substring = true).assertCountEquals(0)
    }

    @Test fun aTeamThatDoesNotNameTheAgentGivesNoStateAndNoEmptyClaim() {
        show(Team(UnitRead.Ready(emptyList()), page()))
        compose.onNodeWithText("The team does not report its state.").assertExists()
        compose.onNodeWithText("Nothing has happened in the last 6 hours.").assertDoesNotExist()
        compose.onNodeWithText("Recent activity").assertDoesNotExist()
    }

    @Test fun anUnknownStateIsNotDrawnAsOne() {
        show(Team(UnitRead.Ready(listOf(working.copy(state = "unknown", note = ""))), page()))
        compose.onNodeWithText("The team does not report its state.").assertExists()
        compose.onNodeWithText("Agent").assertExists()
    }

    private val bobState = AgentState("bob", "bob-rt", "working", "2026-12-08T11:00:00Z", "Writing the plan")

    @Test fun aPersonsStateIsTheOneTheTeamGivesThePersonThroughThePeopleRead() {
        val team = Team(UnitRead.Ready(listOf(working)), page(listOf(
            UnitEvent.Message("1", "2026-12-08T11:30:00Z", "bob-rt", "boss", "Plan is ready"),
            UnitEvent.Message("2", "2026-12-08T11:40:00Z", "builder-1", "boss", "Not for them"))), UnitRead.Ready(listOf(bobState)))
        show(team, member = "bob")
        compose.onNodeWithText("What they are doing now").assertExists()
        compose.onNodeWithText("Person · Working", substring = true).assertExists()
        compose.onNodeWithText("Writing the plan").assertExists()
        compose.onNodeWithText("bob-rt → boss").assertExists()
        compose.onNodeWithText("builder-1 → boss").assertDoesNotExist()
        assertEquals(listOf("people acme/App viewer=alice"), team.asked.filter { it.startsWith("people") || it.startsWith("agents") })
    }

    @Test fun theViewersOwnPageSaysWhatTheyAreDoingNowInTheSecondPerson() {
        show(Team(UnitRead.Ready(emptyList()), page(), UnitRead.Ready(listOf(bobState.copy(id = "alice", name = "alice-rt")))), member = "alice")
        compose.onNodeWithText("What you are doing now").assertExists()
        compose.onNodeWithText("What they are doing now").assertDoesNotExist()
    }

    @Test fun aPersonTheTeamDoesNotNameHasNoStateAndTheAgentsStatesAreNotThePersons() {
        // The answer holds a reading under an agent's id: it is never drawn on a person's page, which looks up only its own id.
        show(Team(UnitRead.Ready(listOf(working)), page(), UnitRead.Ready(listOf(working))), member = "bob")
        compose.onNodeWithText("A member", substring = true).assertExists()
        compose.onNodeWithText("Recent activity").assertDoesNotExist()
        compose.onAllNodesWithText("Person · ", substring = true).assertCountEquals(0)
        compose.onNodeWithText("Reviewing the change").assertDoesNotExist()
    }

    @Test fun aPersonInNoTeamReadsNothingAndSaysNoTeamReportsActivity() {
        val chart = memberChart().let { it.copy(members = it.members.map { member -> if (member.id == "bob") member.copy(team = null) else member }) }
        val team = Team(UnitRead.Ready(emptyList()), page(), UnitRead.Ready(listOf(bobState)))
        compose.setContent { InboxTheme { MemberPage(chart, "bob", "Product", false, {}, {}, team, EmptyCoroutineContext, clock) } }
        compose.onNodeWithText("No team under their unit reports activity.").assertExists()
        compose.waitForIdle()
        assertEquals(emptyList<String>(), team.asked)
    }

    @Test fun aPersonsTeamThatCannotBeReadSaysSo() {
        show(Team(UnitRead.Ready(emptyList()), UnitRead.Failed(Failure.TRANSPORT), UnitRead.Failed(Failure.TRANSPORT)), member = "bob")
        compose.onNodeWithText("The team could not be read, so the state is not known.").assertExists()
        compose.onNodeWithText("App could not be read, so what they did lately is not known.").assertExists()
    }

    @Test fun aPageWithoutReadsHasNoNowSection() {
        show(null)
        compose.onNodeWithText("What they are doing now").assertDoesNotExist()
    }
}
