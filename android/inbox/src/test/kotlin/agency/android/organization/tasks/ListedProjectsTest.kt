package agency.android.organization.tasks

import agency.android.client.organization.tasks.TaskItem
import agency.android.client.organization.tasks.TaskProject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A project whose tasks are all done (n of n) is never in the projects list, whatever n is and however the list is asked for. */
class ListedProjectsTest {
    private fun item(ref: String, status: String) = TaskItem(ref, "Item $ref", status, null, null, emptyList())
    private fun project(ref: String, vararg tasks: String) = TaskProject(item(ref, "inProgress"), tasks.mapIndexed { index, status -> item("$ref-$index", status) })
    private fun listed(vararg projects: TaskProject) = projects.map { ListedProject("app", it) }

    @Test fun aProjectWithEveryTaskDoneIsNotListedWhateverTheNumber() {
        for (n in listOf(1, 2, 3, 14, 200)) assertFalse("$n of $n", isListedProject(project("P", *Array(n) { "done" })))
    }

    @Test fun aProjectWithAnyTaskNotDoneIsListed() {
        assertTrue(isListedProject(project("P", "done", "done", "next")))
        assertTrue(isListedProject(project("P", "backlog")))
        assertTrue(isListedProject(project("P", "done", "unknown")))
        assertTrue(isListedProject(project("P", "inProgress", "done")))
    }

    @Test fun aProjectWithNoTaskIsListedForItIsNotFinishedWithNothing() {
        assertTrue(isListedProject(project("P")))
    }

    @Test fun theListLeavesOutTheFinishedOnesAndKeepsTheOthersInTheirOrder() {
        val board = listed(project("A", "done", "done"), project("B", "next", "done"), project("C"), project("D", "done"), project("E", "backlog"))
        assertEquals(listOf("B", "C", "E"), listedProjects(board).map { it.project.item.ref })
    }

    @Test fun everyWayOfAskingForTheListGoesThroughTheRule() {
        val board = listed(project("A", "done"), project("B", "next"))
        for (filter in listOf(TaskFilters(), TaskFilters(priority = "all"), TaskFilters(assignee = "all"), TaskFilters(project = TaskKey("app", "A")))) {
            assertTrue("a finished project is never in a filtered list", filterProjects(board, filter).none { it.project.item.ref == "A" })
        }
        assertEquals(listOf("B"), filterProjects(board, TaskFilters()).map { it.project.item.ref })
    }

    @Test fun theBoardOfAUnitKeepsTheFinishedProjectForItsTasksButListsNone() {
        val finished = project("A", "done", "done")
        val board = boardOf(listOf(agency.android.client.organization.tasks.TeamTasks("app", listOf(finished, project("B", "next")), emptyList())), { null })
        assertEquals(listOf("A", "B"), board.projects.map { it.project.item.ref })
        assertEquals(listOf("B"), listedProjects(board.projects).map { it.project.item.ref })
        assertEquals(2, board.tasks.count { it.item.status == "done" })
    }
}
