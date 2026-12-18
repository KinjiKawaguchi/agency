package agency.android.organization.tasks.progress

import agency.android.client.node.Failure
import agency.android.client.organization.progress.*
import agency.android.client.organization.tasks.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import agency.android.organization.tasks.*
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #3155: the states the web's bars have, and no number the node did not give. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class ProjectsWithProgressTest {
    @get:Rule val compose = createComposeRule()

    @Test fun aNodeWithoutProgressGetsTheProjectRowsAsTheyAreAndIsNotAskedAgain() {
        val calls = AtomicInteger()
        show(ProjectProgressReads { calls.incrementAndGet(); ProgressRead.Denied })
        compose.onNodeWithText("Readable screens").assertExists()
        compose.onNodeWithTag("progress-bars").assertDoesNotExist()
        compose.onNodeWithTag("progress-loading").assertDoesNotExist()
        compose.mainClock.advanceTimeBy(65_000); compose.waitForIdle()
        assertEquals(1, calls.get())
    }

    @Test fun theNamesWaitInPlaceOfTheBarsWhileTheNodeIsAsked() {
        val release = CountDownLatch(1)
        show(ProjectProgressReads { check(release.await(10, TimeUnit.SECONDS)); ProgressRead.Ready(answer()) }, Dispatchers.IO)
        compose.onNodeWithTag("progress-loading").assertExists()
        compose.onNodeWithText("3 projects").assertDoesNotExist()
        release.countDown()
        compose.waitUntil(5000) { compose.onAllNodesWithTag("progress-bars").fetchSemanticsNodes().isNotEmpty() }
    }

    @Test fun aFailedReadOffersAReloadAndIsNotReadAgainUntilAsked() {
        val calls = AtomicInteger()
        show(ProjectProgressReads { if (calls.incrementAndGet() == 1) ProgressRead.Failed(Failure.TRANSPORT) else ProgressRead.Ready(answer()) })
        compose.onNodeWithText("The progress could not be read.").assertExists()
        compose.onNodeWithText("0").assertDoesNotExist()
        compose.mainClock.advanceTimeBy(65_000); compose.waitForIdle()
        assertEquals(1, calls.get())
        compose.onNodeWithTag("progress-retry").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithTag("progress-bars").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(2, calls.get())
    }

    @Test fun theBarsSayWhatTheNodeGaveAndNameATeamNotRead() {
        show(ProjectProgressReads { ProgressRead.Ready(answer()) })
        compose.onNodeWithText("3 projects").assertExists()
        compose.onNodeWithContentDescription("Readable screens: 2 of 3 tasks done, 2 of them in the last 24 hours").assertExists()
        compose.onNodeWithText("1.5h ago").assertExists()
        compose.onNodeWithContentDescription("Search results: 0 of 0 tasks done, 0 of them in the last 24 hours").assertExists()
        compose.onNodeWithText("More than 24 hours ago").assertExists()
        compose.onNodeWithText("Its team’s progress could not be read.").assertExists()
        compose.onAllNodesWithContentDescription("No progress for 3 hours").assertCountEquals(1)
        compose.onNodeWithContentDescription("Pull requests waiting: 2").assertExists()
        compose.onNodeWithText(CUT).assertDoesNotExist()
    }

    @Test fun aCutTeamOfTheUnitIsSaid() {
        show(ProjectProgressReads { ProgressRead.Ready(answer(cut = listOf("app"))) })
        compose.onNodeWithText(CUT).assertExists()
    }

    @Test fun aCutTeamOutsideTheUnitIsNotSaid() {
        show(ProjectProgressReads { ProgressRead.Ready(answer(cut = listOf("outside"))) })
        compose.onNodeWithTag("progress-bars").assertExists()
        compose.onNodeWithText(CUT).assertDoesNotExist()
    }

    @Test fun pickingAWindowOrTheStalledSaysWhatItHoldsAndAPickIsCleared() {
        show(ProjectProgressReads { ProgressRead.Ready(answer()) })
        compose.onNodeWithContentDescription("In the last hour: 1 task done").performClick()
        compose.onNodeWithText("In the last hour: 1 task done in 1 project").assertExists()
        compose.onNodeWithText("Clear selection").performClick()
        compose.onNodeWithText("3 projects").assertExists()
        compose.onNodeWithContentDescription("3–5 hours ago: 1 task done").performClick()
        compose.onNodeWithText("3–5 hours ago: 1 task done in 1 project").assertExists()
        compose.onNodeWithContentDescription("3–5 hours ago: 1 task done").performClick()
        compose.onNodeWithText("3 projects").assertExists()
        compose.onNodeWithContentDescription("No progress for 3 hours").performClick()
        compose.onNodeWithText("1 project with no progress for 3 hours").assertExists()
    }

    @Test fun aRefusalAfterTheBarsEndsTheReadsAndALaterFailureKeepsTheBars() {
        val calls = AtomicInteger()
        show(ProjectProgressReads { if (calls.incrementAndGet() == 1) ProgressRead.Ready(answer()) else ProgressRead.Denied })
        compose.onNodeWithTag("progress-bars").assertExists()
        compose.mainClock.advanceTimeBy(31_000)
        compose.waitUntil(5000) { compose.onAllNodesWithTag("progress-bars").fetchSemanticsNodes().isEmpty() }
        compose.onNodeWithText("Readable screens").assertExists()
        compose.mainClock.advanceTimeBy(65_000); compose.waitForIdle()
        assertEquals(2, calls.get())
    }

    @Test fun aLaterFailureKeepsTheBarsTheNodeGave() {
        val calls = AtomicInteger()
        show(ProjectProgressReads { if (calls.incrementAndGet() == 1) ProgressRead.Ready(answer()) else ProgressRead.Failed(Failure.TRANSPORT) })
        compose.mainClock.advanceTimeBy(31_000); compose.waitForIdle()
        assertTrue(calls.get() >= 2)
        compose.onNodeWithTag("progress-bars").assertExists()
        compose.onNodeWithText("The progress could not be read.").assertDoesNotExist()
    }

    @Test fun theTasksOfAProjectAreOneDottedFrameFilledByTheDoneOnesSplitByWindowHeldToTheDoneTasksAndNoneForATeamNotRead() {
        show(ProjectProgressReads { ProgressRead.Ready(answer()) })
        // The projects the team of which was read have a frame (the second has no task, so its frame is empty); the one of the team not read has none.
        compose.onAllNodesWithTag("progress-tasks").assertCountEquals(2)
        compose.onNodeWithContentDescription("Readable screens: 2 of 3 tasks done, 2 of them in the last 24 hours").assertExists()
        compose.onNodeWithText("2 of 3 done").assertExists()
        // 5 in the day was held to the 2 done tasks (the most recent window first), so nothing is drawn before the windows.
        compose.onNodeWithTag("progress-tasks-before", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithTag("progress-tasks-unsplit", useUnmergedTree = true).assertDoesNotExist()
        compose.onNodeWithContentDescription("In the last hour: 1 task done", useUnmergedTree = true).assertWidthIsAtLeast(1.dp)
        compose.onNodeWithContentDescription("3–5 hours ago: 1 task done", useUnmergedTree = true).assertWidthIsAtLeast(1.dp)
        compose.onAllNodesWithContentDescription("1–3 hours ago", substring = true, useUnmergedTree = true).assertCountEquals(0)
    }

    @Test fun aNodeThatGivesNoSplitDrawsTheDoneTasksAsOneUnsplitPartAndSaysNothingOfTheDay() {
        show(ProjectProgressReads { ProgressRead.Ready(answer(doneCounts = null)) })
        compose.onNodeWithContentDescription("Readable screens: 2 of 3 tasks done").assertExists()
        compose.onNodeWithTag("progress-tasks-unsplit", useUnmergedTree = true).assertWidthIsAtLeast(1.dp)
        compose.onAllNodesWithContentDescription("task done", substring = true, useUnmergedTree = true).assertCountEquals(0)
        compose.onNodeWithText("2 of 3 done").assertExists()
    }

    @Test fun theDoneTasksOfBeforeTheWindowsAreGrayAndTheWindowsFillFromThereOldestFirst() {
        val tasks = (1..6).map { TaskItem("app#2$it", "task $it", "done", null, null, emptyList()) } + TaskItem("app#27", "open", "next", null, null, emptyList())
        compose.setContent { InboxTheme { Column {
            ProjectsWithProgress(listOf(project("app", "app#1", "Readable screens", children = tasks)), chart(), true, listOf("app"),
                ProjectProgressReads { ProgressRead.Ready(answer(doneCounts = listOf(2, 0, 1, 0, 0))) }, EmptyCoroutineContext, OrganizationWords.forLanguage("en"))
        } } }
        fun bounds(description: String) = compose.onNodeWithContentDescription(description, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val before = bounds("Before the last 24 hours: 3 tasks done")
        val lastHour = bounds("In the last hour: 2 tasks done")
        val older = bounds("3–5 hours ago: 1 task done")
        // From the left: before the windows, then the oldest window, the most recent last, each as wide as its tasks are of all of them (3, 1 and 2 of 7).
        assertTrue(before.right <= older.left + 1 && older.right <= lastHour.left + 1)
        assertEquals(3f, before.width / older.width, 0.1f)
        assertEquals(2f, lastHour.width / older.width, 0.1f)
        assertEquals(before.left, compose.onNodeWithTag("progress-tasks", useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.left, 1f)
        compose.onNodeWithText("6 of 7 done").assertExists()
    }

    @Test fun eachRowShowsThePriorityTheNodeGaveItsProjectBeforeItsNameAndNoneAsNone() {
        show(ProjectProgressReads { ProgressRead.Ready(answer()) })
        compose.onNodeWithContentDescription("Priority High").assertExists()
        compose.onAllNodesWithContentDescription("Priority None").assertCountEquals(2)
    }

    @Test fun aSignInFailureAfterTheBarsEndsTheReads() {
        val calls = AtomicInteger()
        show(ProjectProgressReads { if (calls.incrementAndGet() == 1) ProgressRead.Ready(answer()) else ProgressRead.Failed(Failure.NOT_ADMITTED) })
        compose.mainClock.advanceTimeBy(31_000); compose.waitForIdle()
        assertEquals(2, calls.get())
        compose.mainClock.advanceTimeBy(65_000); compose.waitForIdle()
        assertEquals(2, calls.get())
    }

    private fun show(source: ProjectProgressReads?, reads: CoroutineContext = EmptyCoroutineContext) {
        compose.setContent { InboxTheme { Column {
            ProjectsWithProgress(projects(), chart(), true, listOf("app", "site"), source, reads, OrganizationWords.forLanguage("en"))
        } } }
    }

    private companion object {
        const val NOW = "2026-11-24T12:00:00Z"
        const val CUT = "A team had more progress than the node returns in one read, so the oldest hours show less than happened."
        fun project(team: String, ref: String, title: String, pulls: List<Long> = emptyList(), children: List<TaskItem> = emptyList(), priority: String? = null) = ListedProject(team,
            TaskProject(TaskItem(ref, title, "inProgress", priority, null, pulls.map { TaskPull("acme/app", it, "change $it") }), children))
        /** Two tasks done and one open: the node says 5 became done in the day, more than the tickets' 2 done. */
        fun tasks() = listOf(TaskItem("app#11", "one", "done", null, null, emptyList()), TaskItem("app#12", "two", "done", null, null, emptyList()),
            TaskItem("app#13", "three", "next", null, null, emptyList()))
        fun projects() = listOf(project("app", "app#1", "Readable screens", listOf(7, 8), tasks(), "high"), project("app", "app#2", "Search results"),
            project("site", "site#1", "Site pages"))
        /** The node says 5 became done in the day (1 in the last hour, 4 in 3 to 5 hours ago), more than the tickets' 2 done: the 4 is held to the 1 that is left. */
        fun answer(cut: List<String> = emptyList(), doneCounts: List<Int>? = listOf(1, 0, 4, 0, 0)) = ProjectsProgress("acme", NOW, listOf(1, 3, 5, 12, 24),
            listOf(ProjectProgress("app", "app#1", listOf(1, 0, 2, 0, 0), Instant.parse(NOW).minusSeconds(5400).toString(), doneCounts?.sum(), doneCounts)),
            listOf("site"), cut)
    }
}
