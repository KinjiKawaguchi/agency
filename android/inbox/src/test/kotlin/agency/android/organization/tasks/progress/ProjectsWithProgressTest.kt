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
        compose.onNodeWithContentDescription("Readable screens: 3 progress items").assertExists()
        compose.onNodeWithText("1.5h ago").assertExists()
        compose.onNodeWithContentDescription("Search results: 0 progress items").assertExists()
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
        compose.onNodeWithContentDescription("In the last hour: 1 progress item").performClick()
        compose.onNodeWithText("In the last hour: 1 progress item in 1 project").assertExists()
        compose.onNodeWithText("Clear selection").performClick()
        compose.onNodeWithText("3 projects").assertExists()
        compose.onNodeWithContentDescription("3–5 hours ago: 2 progress items").performClick()
        compose.onNodeWithText("3–5 hours ago: 2 progress items in 1 project").assertExists()
        compose.onNodeWithContentDescription("3–5 hours ago: 2 progress items").performClick()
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

    @Test fun theTasksOfAProjectAreOneBarWithTheDoneInTheDayHeldToTheDoneTasksAndNoneForAProjectWithNoTasksOrATeamNotRead() {
        show(ProjectProgressReads { ProgressRead.Ready(answer()) })
        compose.onAllNodesWithTag("progress-tasks").assertCountEquals(1)
        compose.onNodeWithContentDescription("Readable screens: 2 of 3 tasks done, 2 of them in the last 24 hours").assertExists()
        // The words of the bar and its parts are under the one description a screen reader gets, so they are found in the unmerged tree.
        compose.onNodeWithText("2 of 3 done (2 in the last 24 hours)", useUnmergedTree = true).assertExists()
        // 5 in the day was held to the 2 done tasks, so nothing is drawn before it.
        compose.onNodeWithTag("progress-tasks-before", useUnmergedTree = true).assertWidthIsEqualTo(0.dp)
        compose.onNodeWithTag("progress-tasks-day", useUnmergedTree = true).assertWidthIsAtLeast(1.dp)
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
        fun answer(cut: List<String> = emptyList()) = ProjectsProgress("acme", NOW, listOf(1, 3, 5, 12, 24),
            listOf(ProjectProgress("app", "app#1", listOf(1, 0, 2, 0, 0), Instant.parse(NOW).minusSeconds(5400).toString(), 5, null)),
            listOf("site"), cut)
    }
}
