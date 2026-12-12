package agency.android.organization.tasks

import agency.android.client.reading.Reading
import agency.android.client.node.Failure
import agency.android.client.organization.tasks.*
import agency.android.inbox.InboxTheme
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class UnitTasksPanelTest {
    @get:Rule val compose = createComposeRule()
    @Test fun loadingFailureAndMissingNeverClaimAnEmptyBoard() {
        var read by mutableStateOf<TasksReading>(Reading.Loading)
        var retries = 0
        compose.setContent { InboxTheme { Column { UnitTasksPanel(chart(), "app", read) { retries++ } } } }
        compose.onNodeWithTag("tasks-loading").assertExists()
        compose.onNodeWithText("This unit has no tasks").assertDoesNotExist()
        compose.runOnIdle { read = Reading.Complete(TasksRead.Failed(Failure.TRANSPORT)) }
        compose.onNodeWithTag("tasks-retry").performClick()
        assertEquals(1, retries)
        compose.onNodeWithText("This unit has no tasks").assertDoesNotExist()
        compose.runOnIdle { read = ready(OrgTasks("acme", emptyList(), emptySet())) }
        compose.onNodeWithText("The node’s answer did not include app.").assertExists()
        compose.onNodeWithText("This unit has no tasks").assertDoesNotExist()
    }
    @Test fun emptyAndNoTeamHaveTheirOwnWordsAndDeniedHasNothing() {
        var read by mutableStateOf<TasksReading>(ready(emptyAnswer()))
        var unit by mutableStateOf("app")
        compose.setContent { InboxTheme { UnitTasksPanel(chart(), unit, read) {} } }
        compose.onNodeWithText("This unit has no tasks").assertExists()
        compose.runOnIdle { unit = "empty" }
        compose.onNodeWithText("This unit has no team").assertExists()
        compose.runOnIdle { read = Reading.Complete(TasksRead.Denied) }
        compose.onNodeWithText("This unit has no team").assertDoesNotExist()
    }
    @Test fun rowsHaveNoUnbuiltDestinationAndDoneStartsFolded() {
        val items = listOf(item("1", state = "inProgress"), item("2", state = "done"))
        compose.setContent { InboxTheme { Column(Modifier.verticalScroll(rememberScrollState())) {
            UnitTasksPanel(chart(), "app", ready(emptyAnswer().copy(teams = listOf(TeamTasks("app", emptyList(), items))))) {}
        } } }
        compose.onNodeWithText("Task 1").assertExists().assertHasNoClickAction()
        compose.onNodeWithText("Task 2").assertDoesNotExist()
        compose.onNodeWithTag("tasks-group-done").performScrollTo().performClick()
        compose.onNodeWithText("Task 2").assertExists()
        compose.onNodeWithText("New task").assertDoesNotExist()
    }
    @Test fun pageAndFiltersOperateOnTheActualAnswer() {
        val items = (1..51).map { item("$it", assignee = if (it == 51) "Alice" else null) }
        compose.setContent { InboxTheme { Column(Modifier.verticalScroll(rememberScrollState())) {
            UnitTasksPanel(chart(), "app", ready(emptyAnswer().copy(teams = listOf(TeamTasks("app", emptyList(), items))))) {}
        } } }
        compose.onNodeWithText("Task 51").assertDoesNotExist()
        compose.onNodeWithTag("tasks-more-backlog").performScrollTo().performClick()
        compose.onNodeWithText("Task 51").assertExists()
        compose.onNodeWithTag("tasks-filters").performScrollTo().performClick()
        compose.onNode(hasText("Alice") and hasClickAction()).performClick()
        compose.onNodeWithText("Task 1").assertDoesNotExist()
        compose.onNodeWithText("Task 51").assertExists()
    }
    @Test fun projectProgressCountsChildrenAndPartialNamesDoNotLeakReasons() {
        val project = TaskProject(item("P"), listOf(item("1", state = "done"), item("2")))
        val answer = OrgTasks("acme", listOf(TeamTasks("app", listOf(project), emptyList())), setOf("site", "unknown"))
        compose.setContent { InboxTheme { Column { UnitTasksPanel(chart(), "root", ready(answer)) {} } } }
        compose.onNodeWithText("site could not be read").assertExists()
        compose.onNodeWithText("Projects 1").performClick()
        compose.onNodeWithText("1 of 2").assertExists()
        compose.onNodeWithText("Task P").assertHasNoClickAction()
    }
    @Test fun aProjectWhoseTasksAreAllDoneIsNeitherCountedNorShownInTheProjectsList() {
        val finished = TaskProject(item("F"), listOf(item("1", state = "done"), item("2", state = "done")))
        val open = TaskProject(item("P"), listOf(item("3", state = "done"), item("4")))
        val answer = OrgTasks("acme", listOf(TeamTasks("app", listOf(finished, open), emptyList())), emptySet())
        compose.setContent { InboxTheme { Column { UnitTasksPanel(chart(), "app", ready(answer)) {} } } }
        compose.onNodeWithText("Projects 1").performClick()
        compose.onNodeWithText("Projects 2").assertDoesNotExist()
        compose.onNodeWithText("Task P").assertExists()
        compose.onNodeWithText("Task F").assertDoesNotExist()
        compose.onNodeWithText("2 of 2").assertDoesNotExist()
    }
    @Test fun theAssigneesOfferedForTheProjectsListAreThoseOfTheListedProjectsOnly() {
        val finished = TaskProject(item("F", assignee = "zed"), listOf(item("1", state = "done")))
        val open = TaskProject(item("P", assignee = "amy"), listOf(item("2")))
        val answer = OrgTasks("acme", listOf(TeamTasks("app", listOf(finished, open), emptyList())), emptySet())
        compose.setContent { InboxTheme { Column { UnitTasksPanel(chart(), "app", ready(answer)) {} } } }
        compose.onNodeWithText("Projects 1").performClick()
        compose.onNodeWithTag("tasks-filters").performClick()
        assertTrue("the open project's assignee is offered", compose.onAllNodesWithText("amy").fetchSemanticsNodes().isNotEmpty())
        compose.onAllNodesWithText("zed").assertCountEquals(0)
    }
    @Test fun aProjectAndATaskSeveralTeamsOfOneNodeReadAreShownAndCountedOnceAndNameEveryTeam() {
        val project = TaskProject(item("P"), listOf(item("1", state = "done"), item("2")))
        val answer = OrgTasks("acme", listOf(TeamTasks("app", listOf(project), emptyList()), TeamTasks("site", listOf(project), emptyList())), emptySet())
        compose.setContent { InboxTheme { Column { UnitTasksPanel(chart(), "root", ready(answer)) {} } } }
        compose.onNodeWithText("Tasks 1").assertExists()
        compose.onAllNodesWithText("Task 2").assertCountEquals(1)
        compose.onAllNodesWithText("Team app and site").assertCountEquals(1)
        compose.onNodeWithText("Projects 1").performClick()
        compose.onAllNodesWithText("Task P").assertCountEquals(1)
        compose.onAllNodesWithText("Team app and site").assertCountEquals(1)
        compose.onNodeWithText("1 of 2").assertExists()
    }
}
internal fun emptyAnswer() = OrgTasks("acme", listOf(TeamTasks("app", emptyList(), emptyList())), emptySet())
internal fun ready(answer: OrgTasks) = Reading.Complete(TasksRead.Ready(answer))
