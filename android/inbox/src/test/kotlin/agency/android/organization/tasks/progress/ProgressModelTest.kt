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
            moved("app", "app#3", ago(7200), listOf(0, 0, 0, 0, 0)),
            moved("web", "web#1", ago(60), listOf(0, 0, 0, 0, 0)))))
        assertEquals(listOf("web#1", "app#3", "app#2", "app#1"), rows.map { it.key.ref })
        assertEquals(ProgressRow(TaskKey("web", "web#1"), "web#1 title", true, 60, false, 0, TaskBar(0, 0, listOf(0, 0, 0, 0, 0), 0), null), rows[0])
        assertEquals(listOf(0, 0, 0, 0, 0), rows[2].bar.byWindow)
        assertNull(rows[2].sinceSeconds); assertTrue(rows[2].isStalled)
    }
    @Test fun joinsAProjectOfTheAnswerOnlyToTheSameTeamAndReference() {
        val other = moved("web", "x#1", ago(60), listOf(0, 0, 0, 2, 0))
        val rows = progressRows(listOf(project("app", "x#1", children = listOf(done("x#2"), done("x#3")))), answerOf(listOf(other)))
        assertEquals(listOf(0, 0, 0, 0, 0), rows[0].bar.byWindow)
        assertNull(rows[0].sinceSeconds)
    }
    @Test fun aProjectStallsFromTheStallHoursOnNotASecondBefore() {
        fun at(seconds: Long) = progressRows(listOf(project("app", "app#1")), answerOf(listOf(moved("app", "app#1", ago(seconds))))).single()
        assertFalse(at(STALLED_HOURS * 3600L - 1).isStalled)
        assertTrue(at(STALLED_HOURS * 3600L).isStalled)
    }
    @Test fun aProjectSeveralTeamsListIsReadWhenAnyOfThemWasAndHasTheCountsOfTheFirstWhoseAnswerListsIt() {
        val shared = project("app", "x#1", children = listOf(done("x#2"), done("x#3"), done("x#4"), done("x#5"))).copy(teams = listOf("app", "site"))
        val first = moved("app", "x#1", ago(60), listOf(1, 0, 0, 0, 0))
        val second = moved("site", "x#1", ago(600), listOf(0, 3, 0, 0, 0))
        assertEquals(listOf(1, 0, 0, 0, 0), progressRows(listOf(shared), answerOf(listOf(first, second))).single().bar.byWindow)
        assertEquals(listOf(0, 3, 0, 0, 0), progressRows(listOf(shared), answerOf(listOf(second))).single().bar.byWindow)
        assertEquals(600L, progressRows(listOf(shared), answerOf(listOf(second))).single().sinceSeconds)
        assertEquals("a team that was not read gives no counts", listOf(0, 3, 0, 0, 0),
            progressRows(listOf(shared), answerOf(listOf(first, second), listOf("app"))).single().bar.byWindow)
        val unread = progressRows(listOf(shared), answerOf(emptyList(), listOf("app", "site"))).single()
        assertFalse(unread.isRead); assertNull(unread.bar.byWindow); assertFalse(unread.isStalled)
        val noneListed = progressRows(listOf(shared), answerOf(emptyList(), listOf("app"))).single()
        assertEquals("read by the second team, which lists none: the node's zeros", listOf(0, 0, 0, 0, 0), noneListed.bar.byWindow)
    }
    @Test fun aTeamWhoseProgressWasNotReadHasNoSplitAndIsNeverStalled() {
        val row = progressRows(listOf(project("site", "site#1")), answerOf(emptyList(), listOf("site"))).single()
        assertFalse(row.isRead); assertNull(row.bar.byWindow); assertNull(row.sinceSeconds); assertFalse(row.isStalled)
    }
    @Test fun countsEachOpenPullRequestOfTheProjectAndItsTasksOnce() {
        val project = project("app", "app#1", children = listOf(child("app#2", 41, 42), child("app#3", 42)), numbers = listOf(40))
        assertEquals(3, progressRows(listOf(project), answerOf(emptyList())).single().waiting)
    }
    @Test fun carriesTheTasksAsTheTicketsGiveThemAndTheTasksDoneInEachWindowAsTheNodeGaveThem() {
        val one = project("app", "app#1", children = listOf(done("app#2"), done("app#3"), child("app#4")))
        val listed = answerOf(listOf(moved("app", "app#1", ago(60), listOf(1, 0, 0, 1, 0))))
        assertEquals(TaskBar(3, 2, listOf(1, 0, 0, 1, 0), 0), progressRows(listOf(one), listed).single().bar)
        assertEquals("a project the node does not list had none become done: its zeros", TaskBar(3, 2, listOf(0, 0, 0, 0, 0), 2),
            progressRows(listOf(one), answerOf(emptyList())).single().bar)
        assertEquals("a team that was not read has no split", TaskBar(3, 2, null, 2), progressRows(listOf(one), answerOf(emptyList(), listOf("app"))).single().bar)
    }
    @Test fun carriesThePriorityTheNodeGaveEachProjectAndNoneForOneItGaveNone() {
        val high = project("app", "app#1").let { it.copy(project = it.project.copy(item = it.project.item.copy(priority = "high"))) }
        val rows = progressRows(listOf(high, project("app", "app#2")), answerOf(emptyList()))
        assertEquals(listOf("app#1" to "high", "app#2" to null), rows.map { it.key.ref to it.priority })
    }
    @Test fun noRowHasASplitWhenTheNodeGaveNoneForAProjectNotEvenForTheOnesItDoesNotList() {
        val older = answerOf(listOf(ProjectProgress("app", "app#1", listOf(1, 0, 0, 0, 0), ago(60), null, null)))
        val rows = progressRows(listOf(project("app", "app#1", children = listOf(done("app#3"))), project("app", "app#2")), older)
        assertEquals(listOf(null, null), rows.map { it.bar.byWindow })
        assertEquals("every done task is the one unsplit part", 1, rows[0].bar.before)
    }
    @Test fun aSplitIsDrawnOnlyWhenTheNodeGaveItForEveryProjectItListed() {
        val mixed = answerOf(listOf(moved("app", "app#1", ago(60), listOf(1, 0, 0, 0, 0)), moved("app", "app#2", ago(120), null)))
        val rows = progressRows(listOf(project("app", "app#1", children = listOf(done("app#3"))), project("app", "app#2"), project("app", "app#4")), mixed)
        assertEquals(listOf(null, null, null), rows.map { it.bar.byWindow })
    }
    @Test fun theFrameIsAllTheTasksAndTheDoneOnesAreSplitByWindowWithTheRestBeforeThem() {
        assertEquals(TaskBar(14, 9, listOf(1, 0, 0, 2, 0), 6), taskBarOf(9, 14, listOf(1, 0, 0, 2, 0)))
        assertEquals(TaskBar(4, 4, listOf(0, 0, 0, 0, 0), 4), taskBarOf(4, 4, listOf(0, 0, 0, 0, 0)))
        assertEquals("a project with no task has an empty frame", TaskBar(0, 0, listOf(0, 0, 0, 0, 0), 0), taskBarOf(0, 0, listOf(0, 0, 0, 0, 0)))
    }
    @Test fun noSplitIsOnePartOfTheDoneTasksAndNothingIsSaidOfTheDay() {
        assertEquals(TaskBar(14, 9, null, 9), taskBarOf(9, 14, null))
    }
    @Test fun theCountsAreTakenFromTheMostRecentWindowBackAndHeldToTheDoneTasksSinceTheTwoAnswersAreReadAtDifferentTimes() {
        assertEquals(TaskBar(5, 2, listOf(2, 0, 0, 0, 0), 0), taskBarOf(2, 5, listOf(3, 0, 0, 0, 0)))
        assertEquals("the most recent window is held first", TaskBar(5, 5, listOf(3, 2, 0, 0, 0), 0), taskBarOf(5, 5, listOf(3, 4, 0, 0, 0)))
        assertEquals(TaskBar(6, 3, listOf(0, 1, 0, 0, 0), 2), taskBarOf(3, 6, listOf(0, 1, 0, 0, 0)))
    }
    @Test fun aPickKeepsTheRowsWithTasksDoneInTheWindowOrTheStalledOnesAndEverythingWhenNothingIsPicked() {
        assertTrue(isInPicked(row(listOf(0, 1, 0, 0, 0)), Picked.Window(1)))
        assertFalse(isInPicked(row(listOf(1, 0, 0, 0, 0)), Picked.Window(1)))
        assertFalse(isInPicked(row(null), Picked.Window(1)))
        assertTrue(isInPicked(row(listOf(1, 0, 0, 0, 0), stalled = true), Picked.Stalled))
        assertFalse(isInPicked(row(listOf(1, 0, 0, 0, 0)), Picked.Stalled))
        assertTrue(isInPicked(row(null), null))
    }
    @Test fun aWindowAddsUpTheTasksDoneInItOverTheRowsAndNotTheOnesWithNoSplit() {
        assertEquals(5 to 2, windowSum(listOf(row(listOf(0, 2, 0, 0, 0)), row(listOf(0, 3, 1, 0, 0)), row(listOf(1, 0, 0, 0, 0)), row(null)), 1))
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
        fun done(ref: String) = child(ref).copy(status = "done")
        fun moved(team: String, ref: String, lastAt: String, doneCounts: List<Int>? = listOf(0, 0, 0, 0, 0)) =
            ProjectProgress(team, ref, listOf(1, 0, 0, 0, 0), lastAt, doneCounts?.sum(), doneCounts)
        fun row(byWindow: List<Int>?, stalled: Boolean = false) = ProgressRow(TaskKey("app", "r"), "t", true, null, stalled, 0, TaskBar(9, 3, byWindow, 0), null)
    }
}
