package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.state.ActivityPage
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.UnitStates
import agency.android.client.organization.tasks.*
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

/** The tasks a member's page says they hold, read from the tickets of the org and the name their team gives them. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MemberHeldTest {
    @get:Rule val compose = createComposeRule()
    private val clock = Clock.fixed(Instant.parse("2026-12-08T12:00:00Z"), ZoneOffset.UTC)
    private val builder = AgentState("builder", "builder-1", "working", "2026-12-08T11:00:00Z", "Reviewing the change")
    private val bob = AgentState("bob", "bob-rt", "working", "2026-12-08T11:00:00Z", "Writing the plan")

    private class Team(var agents: UnitRead<List<AgentState>>, var people: UnitRead<List<AgentState>> = UnitRead.Denied) : UnitStates {
        override fun waiting(org: String, team: String) = agency.android.client.organization.state.UnitRead.Denied
        override fun people(org: String, team: String, viewer: String?) = people
        override fun agents(org: String, team: String) = agents
        override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = UnitRead.Unavailable
    }

    private class Tickets(var answer: TasksRead) : UnitTasks {
        var reads = 0
        override fun read(org: String): TasksRead { reads++; return answer }
    }

    private fun item(ref: String, status: String, assignee: String?) = TaskItem(ref, "Do $ref", status, null, assignee, emptyList())
    private fun ready(vararg teams: TeamTasks) = TasksRead.Ready(OrgTasks("acme", teams.toList(), emptySet()))
    private val builderTasks = TeamTasks("App", listOf(TaskProject(item("p1", "inProgress", null).copy(title = "Epic: Launch"),
        listOf(item("a1", "inProgress", "builder-1"), item("a2", "next", "builder-1"), item("a3", "next", "someone")))),
        listOf(item("c1", "backlog", "builder-1"), item("c2", "backlog", "builder-1"), item("c3", "release", "Builder-1")))
    private val opened = mutableListOf<Pair<String, String>>()

    private fun show(team: Team?, tickets: Tickets?, member: String = "builder") = compose.setContent {
        InboxTheme { MemberPage(memberChart(), member, "Product", false, {}, {}, team, EmptyCoroutineContext, clock, tickets, { t, n -> opened += t to n }) }
    }

    @Test fun anAgentHoldsTheTasksUnderTheNameItsTeamGivesItByProjectAndCountsTheBacklog() {
        show(Team(UnitRead.Ready(listOf(builder))), Tickets(ready(builderTasks)))
        compose.onNodeWithText("Tasks they hold 2").assertExists()
        compose.onNodeWithText("Launch").assertExists()
        compose.onNodeWithText("Do a1").assertExists()
        compose.onNodeWithText("Do a2").assertExists()
        compose.onNodeWithText("Do a3").assertDoesNotExist()
        compose.onNodeWithText("Do c3").assertDoesNotExist()
        compose.onNodeWithText("Do c1").assertDoesNotExist()
        compose.onNodeWithText("See 2 tasks in the backlog of App").assertExists()
    }

    @Test fun aTaskAndTheBacklogLineOpenTheTeamsTasksNarrowedToTheNameOfTheMember() {
        show(Team(UnitRead.Ready(listOf(builder))), Tickets(ready(builderTasks)))
        compose.onNodeWithText("Do a2").performClick()
        compose.onNodeWithTag("member-held-backlog").performClick()
        assertEquals(listOf("App" to "builder-1", "App" to "builder-1"), opened)
    }

    @Test fun aPersonHoldsTheTasksUnderTheNameTheirTeamGivesThemThroughThePeopleRead() {
        val team = TeamTasks("App", emptyList(), listOf(item("x1", "inProgress", "bob-rt"), item("x2", "inProgress", "bob")))
        show(Team(UnitRead.Ready(emptyList()), UnitRead.Ready(listOf(bob))), Tickets(ready(team)), member = "bob")
        compose.onNodeWithText("Do x1").assertExists()
        compose.onNodeWithText("Do x2").assertDoesNotExist()
        compose.onNodeWithText("No project").assertExists()
    }

    @Test fun whereTheNodeDoesNotGiveTheTicketsThePageHasNoSection() {
        show(Team(UnitRead.Ready(listOf(builder))), Tickets(TasksRead.Denied))
        compose.onNodeWithText("Tasks they hold", substring = true).assertDoesNotExist()
        compose.onNodeWithText("What they are doing now").assertExists()
    }

    @Test fun aPageWithoutTheTicketsOrWithoutReadsHasNoSection() {
        show(Team(UnitRead.Ready(listOf(builder))), null)
        compose.onNodeWithText("Tasks they hold", substring = true).assertDoesNotExist()
    }

    @Test fun aMemberNoTeamNamesIsSaidToHaveNoTasksFoundAndNotNone() {
        show(Team(UnitRead.Ready(emptyList())), Tickets(ready(builderTasks)))
        compose.onNodeWithText("Their tasks cannot be found, because no team names them.").assertExists()
        compose.onNodeWithText("No tasks in progress, waiting for release or next.").assertDoesNotExist()
    }

    @Test fun aMemberHoldingNothingSaysSoAndATeamThatCouldNotBeReadDoesNot() {
        show(Team(UnitRead.Ready(listOf(builder))), Tickets(ready(TeamTasks("App", emptyList(), emptyList()))))
        compose.onNodeWithText("No tasks in progress, waiting for release or next.").assertExists()
    }

    @Test fun aTeamThatCouldNotBeReadIsNotSaidToHoldNothing() {
        show(Team(UnitRead.Failed(Failure.TRANSPORT)), Tickets(ready(builderTasks)))
        compose.onNodeWithText("App could not be read, so what they hold there is not known.").assertExists()
        compose.onNodeWithText("No tasks in progress, waiting for release or next.").assertDoesNotExist()
    }

    @Test fun aFailedReadOfTheTicketsHasItsRetryThatReadsAgain() {
        val tickets = Tickets(TasksRead.Failed(Failure.TRANSPORT))
        show(Team(UnitRead.Ready(listOf(builder))), tickets)
        compose.onNodeWithText("This page could not be loaded.").assertExists()
        tickets.answer = ready(builderTasks)
        compose.onNodeWithTag("member-held-retry").performClick()
        compose.onNodeWithText("Do a1").assertExists()
    }
}
