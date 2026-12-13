package agency.android.organization.convergence

import agency.android.client.node.Failure
import agency.android.client.organization.convergence.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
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

/** The states of the section under an org's tree, and no version the node did not give (agency#4289). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w390dp-h844dp")
class ConvergenceSectionTest {
    @get:Rule val compose = createComposeRule()

    private fun show(source: ConvergenceReads, reads: CoroutineContext = EmptyCoroutineContext) {
        compose.setContent { InboxTheme {
            ConvergenceSection(source, "acme", reads, OrganizationWords.forLanguage("ja")) { Instant.parse("2026-12-13T09:10:00Z") }
        } }
    }

    @Test fun anOrgTheNodeDoesNotShowItForDrawsNothingAndIsNotAskedAgain() {
        val calls = AtomicInteger()
        show(ConvergenceReads { calls.incrementAndGet(); ConvergenceRead.Denied })
        compose.onNodeWithTag("convergence-acme").assertDoesNotExist()
        compose.onNodeWithText("組織の構成と権限の反映状況").assertDoesNotExist()
        compose.mainClock.advanceTimeBy(95_000); compose.waitForIdle()
        assertEquals(1, calls.get())
    }

    @Test fun barsWaitInPlaceOfTheVersionsWhileTheNodeIsAsked() {
        val release = CountDownLatch(1)
        show(ConvergenceReads { check(release.await(10, TimeUnit.SECONDS)); ConvergenceRead.Ready(answer()) }, Dispatchers.IO)
        compose.onNodeWithTag("convergence-loading").assertExists()
        compose.onNodeWithText("組織の構成と権限の反映状況").assertExists()
        compose.onAllNodesWithText("版", substring = true).assertCountEquals(0)
        release.countDown()
        compose.waitUntil(5000) { compose.onAllNodesWithTag("convergence-newest").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("convergence-loading").assertDoesNotExist()
    }

    @Test fun theNewestAndEachNodeAreDrawnAndOnlyTheLateOneIsMarkedLate() {
        show(ConvergenceReads { ConvergenceRead.Ready(answer()) })
        compose.onNodeWithTag("convergence-newest").assertTextEquals("最新は版 7 です（10 分前から）。")
        compose.onAllNodesWithTag("convergence-node").assertCountEquals(3)
        compose.onAllNodesWithTag("convergence-late").assertCountEquals(1)
        compose.onNodeWithText("10 分以上遅れています").assertExists()
        compose.onNodeWithText("版 6（最新は版 7）").assertExists()
        compose.onNodeWithText("版 7（最新）", substring = true).assertExists()
        compose.onNodeWithText("動いていません: 起動しないか、応答しません", substring = true).assertExists()
        compose.onNodeWithText("Home (このノード)", substring = true).assertExists()
        compose.onNodeWithText("そのノードのリリース 0.4.1", substring = true).assertExists()
        compose.onNodeWithText("odd", substring = true).assertDoesNotExist()
    }

    @Test fun aFailedReadSaysSoAndIsNotReadAgainUntilAsked() {
        val calls = AtomicInteger()
        show(ConvergenceReads { if (calls.incrementAndGet() == 1) ConvergenceRead.Failed(Failure.TRANSPORT) else ConvergenceRead.Ready(answer()) })
        compose.onNodeWithText("組織の構成と権限の反映状況を読み込めませんでした", substring = true).assertExists()
        compose.onNodeWithTag("convergence-newest").assertDoesNotExist()
        compose.mainClock.advanceTimeBy(95_000); compose.waitForIdle()
        assertEquals(1, calls.get())
        compose.onNodeWithTag("convergence-retry").performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithTag("convergence-newest").fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithTag("convergence-retry").assertDoesNotExist()
    }

    @Test fun aSignInThatEndedSaysSoAndIsNotReadAgain() {
        val calls = AtomicInteger()
        show(ConvergenceReads { calls.incrementAndGet(); ConvergenceRead.Failed(Failure.NOT_ADMITTED) })
        compose.onNodeWithText("サインインの有効期限が切れました", substring = true).assertExists()
        compose.mainClock.advanceTimeBy(95_000); compose.waitForIdle()
        assertEquals(1, calls.get())
    }

    @Test fun theVersionsAreReadAgainEveryThirtySecondsAndALaterFailureKeepsWhatWasRead() {
        val calls = AtomicInteger()
        show(ConvergenceReads {
            when (calls.incrementAndGet()) {
                1 -> ConvergenceRead.Ready(answer())
                2 -> ConvergenceRead.Ready(answer(newest = 8, since = "2026-12-13T09:09:00Z"))
                else -> ConvergenceRead.Failed(Failure.TRANSPORT)
            }
        })
        compose.onNodeWithTag("convergence-newest").assertTextContains("版 7", substring = true)
        compose.mainClock.advanceTimeBy(31_000); compose.waitForIdle()
        compose.onNodeWithTag("convergence-newest").assertTextContains("版 8", substring = true)
        compose.mainClock.advanceTimeBy(31_000); compose.waitForIdle()
        assertEquals(3, calls.get())
        compose.onNodeWithTag("convergence-newest").assertTextContains("版 8", substring = true)
        compose.onNodeWithTag("convergence-retry").assertDoesNotExist()
    }
}
