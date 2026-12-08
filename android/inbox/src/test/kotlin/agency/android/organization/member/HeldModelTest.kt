package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.tasks.*
import agency.android.client.reading.Reading
import agency.android.organization.tasks.ListedTask
import agency.android.organization.tasks.TaskKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Which tasks are a member's: the name their team gives them, exactly, in that team's board and no other. */
class HeldModelTest {
    private fun task(ref: String, status: String, assignee: String?, team: String = "App", project: String? = null) =
        ListedTask(team, TaskItem(ref, "Title $ref", status, null, assignee, emptyList()), project?.let { TaskKey(team, it) }, project?.let { "Project $it" })

    private fun refs(held: Held) = held.groups.map { group -> group.projectTitle to group.tasks.map { it.ref } }

    @Test fun aTaskIsTheMembersOnlyWhenItsAssigneeIsTheNameTheirTeamGivesThemLetterForLetter() {
        val held = heldOf(listOf(
            task("t1", "inProgress", "builder-1"),
            task("t2", "inProgress", "Builder-1"),
            task("t3", "inProgress", "builder-1 "),
            task("t4", "inProgress", " builder-1"),
            task("t5", "inProgress", "builder-1 "),
            task("t6", "inProgress", "builder"),
            task("t7", "inProgress", "builder-12"),
            task("t8", "inProgress", null),
            task("b1", "backlog", "builder-1"), task("b2", "backlog", "Builder-1"), task("b3", "backlog", "builder-1 ")), "App", "builder-1")
        assertEquals(listOf(null to listOf("t1")), refs(held))
        assertEquals(1, held.backlog)
    }

    @Test fun theSameNameInAnotherTeamIsAnotherMemberAndItsTasksAreNotTheirs() {
        val held = heldOf(listOf(
            task("t1", "inProgress", "builder-1", team = "App"),
            task("t2", "inProgress", "builder-1", team = "Platform"),
            task("b1", "backlog", "builder-1", team = "Platform")), "App", "builder-1")
        assertEquals(listOf(null to listOf("t1")), refs(held))
        assertEquals(0, held.backlog)
    }

    @Test fun anEmptyNameIsNobodysAndMatchesNoTaskWithoutAnAssignee() {
        assertEquals(Held(emptyList(), 0), heldOf(listOf(task("t1", "inProgress", null), task("b1", "backlog", null)), "App", "x"))
    }

    @Test fun onlyInProgressWaitingForReleaseAndNextAreListedInThatOrderAndTheBacklogIsOnlyCounted() {
        val held = heldOf(listOf(
            task("n", "next", "me"), task("d", "done", "me"), task("r", "release", "me"), task("b1", "backlog", "me"),
            task("u", "unknown", "me"), task("i", "inProgress", "me"), task("b2", "backlog", "me")), "App", "me")
        assertEquals(listOf(null to listOf("i", "r", "n")), refs(held))
        assertEquals(2, held.backlog)
    }

    @Test fun projectsComeInTheOrderTheNodeGaveThemAndTasksInNoProjectComeLast() {
        val held = heldOf(listOf(
            task("loose", "inProgress", "me"),
            task("b-next", "next", "me", project = "B"), task("a1", "inProgress", "me", project = "A"),
            task("b-now", "inProgress", "me", project = "B"), task("a2", "release", "me", project = "A")), "App", "me")
        assertEquals(listOf("Project B" to listOf("b-now", "b-next"), "Project A" to listOf("a1", "a2"), null to listOf("loose")), refs(held))
    }

    private val chart = memberChart()
    private val known = NowReading.Known(AgentState("builder", "builder-1", "working", null, ""))
    private fun ready(vararg teams: TeamTasks, unavailable: Set<String> = emptySet()): Reading<TasksRead, Nothing> =
        Reading.Complete(TasksRead.Ready(OrgTasks("acme", teams.toList(), unavailable)))
    private fun reading(now: NowReading, tasks: Reading<TasksRead, Nothing>, member: String = "builder") =
        heldReadingOf(chart, chart.members.first { it.id == member }, now, tasks)
    private val board = TeamTasks("App", emptyList(), listOf(TaskItem("t1", "T", "next", null, "builder-1", emptyList())))

    @Test fun whereTheNodeDoesNotGiveTheTicketsThereIsNoSectionWhateverTheTeamSays() {
        for (now in listOf(known, NowReading.NotReported, NowReading.TeamFailed, NowReading.Awaiting)) {
            assertNull(now.toString(), reading(now, Reading.Complete(TasksRead.Denied)))
        }
        assertNull(reading(known, Reading.Complete(TasksRead.Denied), member = "bob"))
    }

    @Test fun nothingIsSaidWhileTheTicketsOrTheTeamAreStillBeingRead() {
        assertEquals(HeldReading.Awaiting, reading(known, Reading.Loading))
        assertEquals(HeldReading.Awaiting, reading(NowReading.NotReported, Reading.Loading))
        assertEquals(HeldReading.Awaiting, reading(NowReading.Awaiting, ready(board)))
    }

    @Test fun aMemberNoTeamNamesHasNoTasksFoundWhateverTheTicketsSay() {
        assertEquals(HeldReading.Unnamed, reading(NowReading.NotReported, ready(board)))
        assertEquals(HeldReading.Unnamed, reading(NowReading.NotReported, Reading.Complete(TasksRead.Failed(Failure.TRANSPORT))))
        val noTeam = chart.copy(members = chart.members.map { if (it.id == "builder") it.copy(team = null) else it })
        assertEquals(HeldReading.Unnamed, heldReadingOf(noTeam, noTeam.members.first { it.id == "builder" }, known, ready(board)))
    }

    @Test fun aTeamThatCouldNotBeReadOrWhoseBoardTheTicketsLackIsNotSaidToHoldNothing() {
        assertEquals(HeldReading.Unread("App"), reading(NowReading.TeamFailed, ready(board)))
        assertEquals(HeldReading.Unread("App"), reading(known, ready(TeamTasks("Platform", emptyList(), emptyList()))))
        assertEquals(HeldReading.Unread("App"), reading(known, ready(unavailable = setOf("App"))))
    }

    @Test fun aFailedReadOfTheTicketsIsTheSectionsFailureOnlyForAMemberTheTeamNames() {
        assertEquals(HeldReading.Failed, reading(known, Reading.Complete(TasksRead.Failed(Failure.TRANSPORT))))
        assertEquals(HeldReading.Failed, reading(known, Reading.Unreadable(emptyList())))
    }

    @Test fun aMemberTheTeamNamesHoldsTheTasksOfTheirTeamsBoardUnderThatName() {
        val answer = reading(known, ready(board, TeamTasks("Platform", emptyList(), listOf(TaskItem("t2", "T", "next", null, "builder-1", emptyList())))))
        assertEquals(HeldReading.Known("App", "builder-1", Held(listOf(HeldGroup(null, listOf(board.withoutProject[0]))), 0)), answer)
    }
}
