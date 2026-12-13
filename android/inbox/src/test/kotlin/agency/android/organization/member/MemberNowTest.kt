package agency.android.organization.member

import agency.android.organization.teamViewOf
import agency.android.organization.unit
import agency.android.client.node.Failure
import agency.android.client.organization.ChartTeam
import agency.android.client.organization.OrganizationChart
import agency.android.client.organization.state.ActivityPage
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import agency.android.client.organization.state.UnitStates
import agency.android.client.organization.tasks.OrgTasks
import agency.android.client.organization.tasks.TaskItem
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.organization.tasks.TeamTasks
import agency.android.client.organization.tasks.UnitTasks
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
        override fun view(org: String, team: String) = teamViewOf(
            agents = { asked += "agents $org/$team"; agents },
            people = { viewer -> asked += "people $org/$team viewer=$viewer"; people },
        )
        override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> { asked += "activity $org/$team since $since"; return activity }
    }

    private fun page(events: List<UnitEvent> = emptyList()) = UnitRead.Ready(ActivityPage("2026-12-08T12:00:00Z", events, false, "2026-12-08T12:00:00Z"))

    /** The org of the fixtures, with the unit App as the team that reports: the page reads the teams of the unit a member sits in. */
    private fun teamChart() = memberChart().let { chart ->
        chart.copy(units = chart.units.map { if (it.id == "App") it.copy(team = ChartTeam("node")) else it })
    }

    private fun show(team: UnitStates?, member: String = "builder", chart: OrganizationChart = teamChart(), tickets: UnitTasks? = null) = compose.setContent {
        InboxTheme { MemberPage(chart, member, "Product", false, {}, {}, team, EmptyCoroutineContext, clock, tickets) }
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

    @Test fun anAgentNoTeamNamesHasNoStateAndTheListSaysNothingMovedUnderTheirName() {
        // As the web and Apple do: an agent's page always has the list, read in the teams of its unit.
        show(Team(UnitRead.Ready(emptyList()), page()))
        compose.onNodeWithText("The team does not report its state.").assertExists()
        compose.onNodeWithText("Recent activity").assertExists()
        compose.onNodeWithText("Nothing has happened in the last 6 hours.").assertExists()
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

    @Test fun anAgentInNoTeamReadsNothingAndSaysNoTeamReportsActivity() {
        val chart = memberChart().let { it.copy(members = it.members.map { member -> if (member.id == "builder") member.copy(unit = null, team = null) else member }) }
        val team = Team(UnitRead.Ready(listOf(working)), page())
        show(team, chart = chart)
        compose.onNodeWithText("No team under their unit reports activity.").assertExists()
        compose.waitForIdle()
        assertEquals(emptyList<String>(), team.asked)
    }

    @Test fun aPersonInNoTeamNoTeamNamesHasNoListAtAll() {
        val chart = memberChart().let { it.copy(members = it.members.map { member -> if (member.id == "bob") member.copy(team = null) else member }) }
        val team = Team(UnitRead.Ready(emptyList()), page(), UnitRead.Ready(listOf(bobState)))
        show(team, "bob", chart)
        compose.waitForIdle()
        compose.onNodeWithText("Recent activity").assertDoesNotExist()
        assertEquals(emptyList<String>(), team.asked.filter { it.startsWith("activity") })
    }

    @Test fun aPersonsTeamThatCannotBeReadSaysSo() {
        show(Team(UnitRead.Ready(emptyList()), UnitRead.Failed(Failure.TRANSPORT), UnitRead.Failed(Failure.TRANSPORT)), member = "bob")
        compose.onNodeWithText("The team could not be read, so the state is not known.").assertExists()
        // No team is known to name the person, so no list is read for them (as on the web): the one sentence says what could not be read.
        compose.onNodeWithText("Recent activity").assertDoesNotExist()
    }

    /** Teams that answer each in their own way: agents and activity by team, a team that is not named is refused. */
    private class PerTeam(val agents: Map<String, UnitRead<List<AgentState>>>, val activity: Map<String, UnitRead<ActivityPage>>) : UnitStates {
        val asked = mutableListOf<String>()
        override fun view(org: String, team: String) = teamViewOf(agents = { agents[team] ?: UnitRead.Denied })
        override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> { asked += team; return activity[team] ?: UnitRead.Denied }
    }

    private fun teamsChart() = memberChart().let { chart ->
        chart.copy(units = listOf(chart.units[0]) + listOf("App", "Docs", "Ops").map { id -> unit(id, "Product").copy(team = ChartTeam("node")) },
            members = chart.members.map { if (it.id == "builder") it.copy(unit = "Product", team = "App") else it })
    }

    @Test fun anAgentOfAUnitIsReadInEveryTeamUnderItEachRowToldByItsTeamUnderTheNameThatTeamGivesThem() {
        val teams = PerTeam(
            mapOf("App" to UnitRead.Ready(listOf(working)), "Docs" to UnitRead.Ready(listOf(working.copy(name = "writer-2"))), "Ops" to UnitRead.Ready(emptyList())),
            mapOf("App" to page(listOf(UnitEvent.Message("1", "2026-12-08T11:30:00Z", "builder-1", "boss", "Done with the review"),
                    UnitEvent.Message("2", "2026-12-08T11:31:00Z", "writer-2", "boss", "A name of another team"))),
                "Docs" to page(listOf(UnitEvent.Item("3", "2026-12-08T11:40:00Z", "prOpened", "D-4", "Review the guide", null, null, null, "writer-2"))),
                "Ops" to UnitRead.Failed(Failure.TRANSPORT)))
        show(teams, chart = teamsChart())
        compose.waitForIdle()
        compose.onNodeWithText("builder-1 → boss").assertExists()
        compose.onNodeWithText("D-4: a pull request was opened").assertExists()
        compose.onNodeWithText("writer-2 → boss").assertDoesNotExist()
        compose.onNodeWithText("Docs").assertExists()
        compose.onNodeWithText("Ops could not be read, so what they did lately is not known.").assertExists()
        assertEquals(setOf("App", "Docs", "Ops"), teams.asked.toSet())
    }

    @Test fun aTeamThatNamesAPersonOutsideTheirUnitIsReadForThem() {
        val chart = teamsChart().let { it.copy(members = it.members.map { member -> if (member.id == "bob") member.copy(unit = "Product", team = null) else member }) }
        val teams = PerTeam(emptyMap(), mapOf("Docs" to page(listOf(UnitEvent.Message("1", "2026-12-08T11:30:00Z", "bob-rt", "boss", "From the docs team")))))
        val people = object : UnitStates {
            override fun view(org: String, team: String) = teamViewOf(people = { if (team == "Docs") UnitRead.Ready(listOf(bobState)) else UnitRead.Ready(emptyList()) })
            override fun activity(org: String, team: String, since: String) = teams.activity(org, team, since)
        }
        show(people, "bob", chart)
        compose.waitForIdle()
        compose.onNodeWithText("bob-rt → boss").assertExists()
        assertEquals(setOf("Docs"), teams.asked.toSet())
    }

    private fun move(id: String, at: String, ref: String) = UnitEvent.Item(id, at, "statusChanged", ref, "Do $ref", null, "next", "inProgress")

    /** Tickets of the team App in which the member (named builder-1 there) holds the refs given. */
    private fun ticketsHolding(vararg refs: String) = UnitTasks {
        TasksRead.Ready(OrgTasks("acme", listOf(TeamTasks("App", emptyList(), refs.map { TaskItem(it, "Do $it", "next", null, "builder-1", emptyList()) })), emptySet()))
    }

    @Test fun theMovesOfTheTasksTheMemberHoldsAreListedWithTheirRefsFromTheTickets() {
        val team = Team(UnitRead.Ready(listOf(working)), page(listOf(move("1", "2026-12-08T11:30:00Z", "T-9"), move("2", "2026-12-08T11:31:00Z", "T-8"))))
        show(team, tickets = ticketsHolding("T-9"))
        compose.waitForIdle()
        compose.onNodeWithText("T-9: ", substring = true).assertExists()
        compose.onNodeWithText("T-8: ", substring = true).assertDoesNotExist()
    }

    @Test fun whereTheViewerIsNotGivenTheTicketsNoMoveIsListedAndTheListSaysNothingMoved() {
        val team = Team(UnitRead.Ready(listOf(working)), page(listOf(move("1", "2026-12-08T11:30:00Z", "T-9"))))
        show(team, tickets = null)
        compose.waitForIdle()
        compose.onNodeWithText("T-9: ", substring = true).assertDoesNotExist()
        compose.onNodeWithText("Nothing has happened in the last 6 hours.").assertExists()
    }

    @Test fun aPageWithoutReadsHasNoNowSection() {
        show(null)
        compose.onNodeWithText("What they are doing now").assertDoesNotExist()
    }
}
