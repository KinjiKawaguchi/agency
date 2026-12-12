package agency.android.organization.tasks.progress

import agency.android.client.organization.progress.*
import agency.android.client.organization.tasks.*
import agency.android.organization.tasks.*
import java.time.Instant
import org.junit.Assert.*
import org.junit.Test

/** The web's progressModel tests, for the same rows. */
class ProgressModelTest {
    @Test fun movedProjectsComeFirstTheMostRecentFirstThenTheOthersInTheirOrderWithTheNodesZeros() {
        val projects = listOf(project("app", "app#1", "next"), project("app", "app#2"), project("app", "app#3"), project("web", "web#1"))
        // In the Projects view's order (state, then priority), as the panel hands them over.
        val rows = progressRows(filterProjects(projects, TaskFilters()), answerOf(listOf(
            ProjectProgress("app", "app#3", listOf(0, 2, 0, 0, 0), ago(7200), 0, null),
            ProjectProgress("web", "web#1", listOf(1, 0, 0, 0, 1), ago(60), 0, null))))
        assertEquals(listOf("web#1", "app#3", "app#2", "app#1"), rows.map { it.key.ref })
        assertEquals(ProgressRow(TaskKey("web", "web#1"), "web#1 title", listOf(1, 0, 0, 0, 1), 2, 60, false, 0, 0, 0, 0, null), rows[0])
        assertEquals(listOf(0, 0, 0, 0, 0), rows[2].counts)
        assertEquals(0, rows[2].total); assertNull(rows[2].sinceSeconds); assertTrue(rows[2].isStalled)
    }
    @Test fun joinsAProjectOfTheAnswerOnlyToTheSameTeamAndReference() {
        val rows = progressRows(listOf(project("app", "x#1")), answerOf(listOf(ProjectProgress("web", "x#1", listOf(1, 0, 0, 0, 0), ago(60), 0, null))))
        assertEquals(0, rows[0].total)
    }
    @Test fun aProjectStallsFromTheStallHoursOnNotASecondBefore() {
        fun at(seconds: Long) = progressRows(listOf(project("app", "app#1")),
            answerOf(listOf(ProjectProgress("app", "app#1", listOf(0, 0, 1, 0, 0), ago(seconds), 0, null)))).single()
        assertFalse(at(STALLED_HOURS * 3600L - 1).isStalled)
        assertTrue(at(STALLED_HOURS * 3600L).isStalled)
    }
    @Test fun aProjectSeveralTeamsListIsReadWhenAnyOfThemWasAndHasTheCountsOfTheFirstWhoseAnswerListsIt() {
        val shared = project("app", "x#1").copy(teams = listOf("app", "site"))
        val both = answerOf(listOf(ProjectProgress("app", "x#1", listOf(1, 0, 0, 0, 0), ago(60), 0, null), ProjectProgress("site", "x#1", listOf(0, 4, 0, 0, 0), ago(600), 0, null)))
        assertEquals(listOf(1, 0, 0, 0, 0), progressRows(listOf(shared), both).single().counts)
        val second = answerOf(listOf(ProjectProgress("site", "x#1", listOf(0, 4, 0, 0, 0), ago(600), 0, null)))
        assertEquals(listOf(0, 4, 0, 0, 0), progressRows(listOf(shared), second).single().counts)
        assertEquals(600L, progressRows(listOf(shared), second).single().sinceSeconds)
        val firstUnread = answerOf(listOf(ProjectProgress("app", "x#1", listOf(9, 0, 0, 0, 0), ago(60), 0, null), ProjectProgress("site", "x#1", listOf(0, 4, 0, 0, 0), ago(600), 0, null)), listOf("app"))
        assertEquals("a team that was not read gives no counts", listOf(0, 4, 0, 0, 0), progressRows(listOf(shared), firstUnread).single().counts)
        val unread = progressRows(listOf(shared), answerOf(emptyList(), listOf("app", "site"))).single()
        assertNull(unread.counts); assertFalse(unread.isStalled)
        val noneListed = progressRows(listOf(shared), answerOf(emptyList(), listOf("app"))).single()
        assertEquals("read by the second team, which lists none: the node's zeros", listOf(0, 0, 0, 0, 0), noneListed.counts)
    }
    @Test fun aTeamWhoseProgressWasNotReadHasNoCountAndIsNeverStalled() {
        val row = progressRows(listOf(project("site", "site#1")), answerOf(emptyList(), listOf("site"))).single()
        assertNull(row.counts); assertEquals(0, row.total); assertNull(row.sinceSeconds); assertFalse(row.isStalled)
    }
    @Test fun countsEachOpenPullRequestOfTheProjectAndItsTasksOnce() {
        val project = project("app", "app#1", children = listOf(child("app#2", 41, 42), child("app#3", 42)), numbers = listOf(40))
        assertEquals(3, progressRows(listOf(project), answerOf(emptyList())).single().waiting)
    }
    @Test fun carriesTheTasksAsTheTicketsGiveThemAndTheTasksDoneInTheDayAsTheNodeGaveThem() {
        fun done(ref: String) = child(ref).copy(status = "done")
        val one = project("app", "app#1", children = listOf(done("app#2"), done("app#3"), child("app#4")))
        val listed = answerOf(listOf(ProjectProgress("app", "app#1", listOf(1, 0, 0, 0, 0), ago(60), 2, null)))
        assertEquals(Triple(2, 3, 2), progressRows(listOf(one), listed).single().let { Triple(it.tasksDone, it.tasksTotal, it.doneIn24Hours) })
        assertEquals("a project the node does not list had none become done: its 0", 0, progressRows(listOf(one), answerOf(emptyList())).single().doneIn24Hours)
        assertNull("a team that was not read has no count of the day", progressRows(listOf(one), answerOf(emptyList(), listOf("app"))).single().doneIn24Hours)
    }
    @Test fun carriesThePriorityTheNodeGaveEachProjectAndNoneForOneItGaveNone() {
        val high = project("app", "app#1").let { it.copy(project = it.project.copy(item = it.project.item.copy(priority = "high"))) }
        val rows = progressRows(listOf(high, project("app", "app#2")), answerOf(emptyList()))
        assertEquals(listOf("app#1" to "high", "app#2" to null), rows.map { it.key.ref to it.priority })
    }
    @Test fun noRowHasACountOfTheDayWhenTheNodeOfAnOlderReleaseGaveNoneForAProjectNotEvenForTheOnesItDoesNotList() {
        val older = answerOf(listOf(ProjectProgress("app", "app#1", listOf(1, 0, 0, 0, 0), ago(60), null, null)))
        val rows = progressRows(listOf(project("app", "app#1"), project("app", "app#2")), older)
        assertEquals(listOf(null, null), rows.map { it.doneIn24Hours })
        assertEquals(listOf(listOf(1, 0, 0, 0, 0), listOf(0, 0, 0, 0, 0)), rows.map { it.counts })
    }
    @Test fun theTasksOfAProjectAreTheDoneOnesBeforeTheDayTheOnesInItAndTheRest() {
        assertEquals(TaskParts(6, 3, 5, 14), taskParts(9, 14, 3))
        assertEquals(TaskParts(4, 0, 0, 4), taskParts(4, 4, 0))
    }
    @Test fun thePartInTheDayIsHeldToTheDoneTasksSinceTheTwoAnswersAreReadAtDifferentTimes() {
        assertEquals(TaskParts(0, 2, 3, 5), taskParts(2, 5, 7))
    }
    @Test fun theBarIsNoLongerThanTheTicketsSayAndAtLeastTheDoneTasks() {
        assertEquals(TaskParts(5, 1, 0, 6), taskParts(6, 4, 1))
    }
    @Test fun aPickKeepsTheRowsWithItemsInTheWindowOrTheStalledOnesAndEverythingWhenNothingIsPicked() {
        assertTrue(isInPicked(row(listOf(0, 1, 0, 0, 0)), Picked.Window(1)))
        assertFalse(isInPicked(row(listOf(1, 0, 0, 0, 0)), Picked.Window(1)))
        assertFalse(isInPicked(row(null), Picked.Window(1)))
        assertTrue(isInPicked(row(listOf(1, 0, 0, 0, 0), stalled = true), Picked.Stalled))
        assertFalse(isInPicked(row(listOf(1, 0, 0, 0, 0)), Picked.Stalled))
        assertTrue(isInPicked(row(null), null))
    }
    @Test fun aWindowAddsUpOverTheRowsThatWereRead() {
        assertEquals(5 to 2, windowSum(listOf(row(listOf(0, 2, 0, 0, 0)), row(listOf(0, 3, 1, 0, 0)), row(listOf(1, 0, 0, 0, 0)), row(null)), 1))
    }
    @Test fun everyBarIsDrawnAgainstTheLongestAndAnEmptyListAgainstOne() {
        assertEquals(7, scaleOf(listOf(row(listOf(1, 0, 0, 0, 0)), row(listOf(3, 4, 0, 0, 0)))))
        assertEquals(1, scaleOf(listOf(row(listOf(0, 0, 0, 0, 0)))))
        assertEquals(1, scaleOf(emptyList()))
    }
    @Test fun theWindowsAreSpansFromTheEndOfTheOneBefore() {
        assertEquals(listOf(0 to 1, 1 to 3, 3 to 5, 5 to 12, 12 to 24), spansOf(listOf(1, 3, 5, 12, 24)))
    }

    private companion object {
        const val NOW = "2026-11-24T12:00:00Z"
        fun ago(seconds: Long) = Instant.parse(NOW).minusSeconds(seconds).toString()
        fun answerOf(projects: List<ProjectProgress>, unavailable: List<String> = emptyList()) =
            ProjectsProgress("acme", NOW, listOf(1, 3, 5, 12, 24), projects, unavailable, emptyList())
        fun pull(number: Long) = TaskPull("acme/app", number, "feat: change $number")
        fun child(ref: String, vararg numbers: Long) = TaskItem(ref, ref, "next", null, null, numbers.map(::pull))
        fun project(team: String, ref: String, status: String = "inProgress", children: List<TaskItem> = emptyList(), numbers: List<Long> = emptyList()) =
            ListedProject(team, TaskProject(TaskItem(ref, "$ref title", status, null, null, numbers.map(::pull)), children))
        fun row(counts: List<Int>?, stalled: Boolean = false) = ProgressRow(TaskKey("app", "r"), "t", counts, counts?.sum() ?: 0, null, stalled, 0, 0, 0, null, null)
    }
}
