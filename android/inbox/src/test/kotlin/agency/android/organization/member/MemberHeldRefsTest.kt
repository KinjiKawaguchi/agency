package agency.android.organization.member

import agency.android.client.node.Failure
import agency.android.client.organization.tasks.OrgTasks
import agency.android.client.organization.tasks.TaskItem
import agency.android.client.organization.tasks.TaskProject
import agency.android.client.organization.tasks.TasksRead
import agency.android.client.organization.tasks.TeamTasks
import agency.android.client.reading.Reading
import org.junit.Assert.assertEquals
import org.junit.Test

/** Which refs a member holds, from the tickets and the names the teams give them. */
class MemberHeldRefsTest {
    private fun task(ref: String, status: String, assignee: String?) = TaskItem(ref, "Title", status, null, assignee, emptyList())
    private val names = mapOf("dev" to "builder-1", "docs" to "writer-2")
    private val dev = TeamTasks("dev", listOf(TaskProject(task("P-1", "inProgress", "builder-1"), listOf(task("T-1", "next", "builder-1"), task("T-2", "done", "boss"), task("T-3", "backlog", "builder-1")))),
        listOf(task("T-4", "release", "builder-1"), task("T-5", "next", null), task("T-6", "next", "Builder-1")))
    private val docs = TeamTasks("docs", emptyList(), listOf(task("D-1", "next", "builder-1"), task("D-2", "done", "writer-2")))
    private fun ready(vararg teams: TeamTasks) = Reading.Complete(TasksRead.Ready(OrgTasks("acme", teams.toList(), emptySet())))

    @Test fun theTicketsAskedAreWaitedForAndAnswerNoRefsYet() {
        assertEquals(HeldRefs(emptySet(), true), heldRefsOf(Reading.Loading, names))
    }

    @Test fun ticketsTheViewerIsNotGivenOrThatCouldNotBeReadGiveNoRefsAndAreNotWaitedFor() {
        assertEquals(HeldRefs(emptySet(), false), heldRefsOf(Reading.Complete(TasksRead.Denied), names))
        assertEquals(HeldRefs(emptySet(), false), heldRefsOf(Reading.Complete(TasksRead.Failed(Failure.TRANSPORT)), names))
    }

    @Test fun aMemberHoldsTheProjectsAndTasksInAnyStateWhoseAssigneeIsTheNameOfTheTeamOfThatBoardExactly() {
        assertEquals(HeldRefs(setOf("P-1", "T-1", "T-3", "T-4", "D-2"), false), heldRefsOf(ready(dev, docs), names))
    }

    @Test fun aBoardOfATeamThatDoesNotNameTheMemberHoldsNothingOfTheirs() {
        assertEquals(HeldRefs(setOf("P-1", "T-1", "T-3", "T-4"), false), heldRefsOf(ready(dev, docs), mapOf("dev" to "builder-1")))
        assertEquals(HeldRefs(emptySet(), false), heldRefsOf(ready(dev, docs), emptyMap()))
    }
}
