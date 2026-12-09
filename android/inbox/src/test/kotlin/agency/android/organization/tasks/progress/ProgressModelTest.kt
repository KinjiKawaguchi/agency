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
            ProjectProgress("app", "app#3", listOf(0, 2, 0, 0, 0), ago(7200)),
            ProjectProgress("web", "web#1", listOf(1, 0, 0, 0, 1), ago(60)))))
        assertEquals(listOf("web#1", "app#3", "app#2", "app#1"), rows.map { it.key.ref })
        assertEquals(ProgressRow(TaskKey("web", "web#1"), "web#1 title", listOf(1, 0, 0, 0, 1), 2, 60, false, 0), rows[0])
        assertEquals(listOf(0, 0, 0, 0, 0), rows[2].counts)
        assertEquals(0, rows[2].total); assertNull(rows[2].sinceSeconds); assertTrue(rows[2].isStalled)
    }
    @Test fun joinsAProjectOfTheAnswerOnlyToTheSameTeamAndReference() {
        val rows = progressRows(listOf(project("app", "x#1")), answerOf(listOf(ProjectProgress("web", "x#1", listOf(1, 0, 0, 0, 0), ago(60)))))
        assertEquals(0, rows[0].total)
    }
    @Test fun aProjectStallsFromTheStallHoursOnNotASecondBefore() {
        fun at(seconds: Long) = progressRows(listOf(project("app", "app#1")),
            answerOf(listOf(ProjectProgress("app", "app#1", listOf(0, 0, 1, 0, 0), ago(seconds))))).single()
        assertFalse(at(STALLED_HOURS * 3600L - 1).isStalled)
        assertTrue(at(STALLED_HOURS * 3600L).isStalled)
    }
    @Test fun aProjectSeveralTeamsListIsReadWhenAnyOfThemWasAndHasTheCountsOfTheFirstWhoseAnswerListsIt() {
        val shared = project("app", "x#1").copy(teams = listOf("app", "site"))
        val both = answerOf(listOf(ProjectProgress("app", "x#1", listOf(1, 0, 0, 0, 0), ago(60)), ProjectProgress("site", "x#1", listOf(0, 4, 0, 0, 0), ago(600))))
        assertEquals(listOf(1, 0, 0, 0, 0), progressRows(listOf(shared), both).single().counts)
        val second = answerOf(listOf(ProjectProgress("site", "x#1", listOf(0, 4, 0, 0, 0), ago(600))))
        assertEquals(listOf(0, 4, 0, 0, 0), progressRows(listOf(shared), second).single().counts)
        assertEquals(600L, progressRows(listOf(shared), second).single().sinceSeconds)
        val firstUnread = answerOf(listOf(ProjectProgress("app", "x#1", listOf(9, 0, 0, 0, 0), ago(60)), ProjectProgress("site", "x#1", listOf(0, 4, 0, 0, 0), ago(600))), listOf("app"))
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
        fun row(counts: List<Int>?, stalled: Boolean = false) = ProgressRow(TaskKey("app", "r"), "t", counts, counts?.sum() ?: 0, null, stalled, 0)
    }
}
