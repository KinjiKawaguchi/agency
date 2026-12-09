package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.*
import agency.android.inbox.InboxTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The units the tree marks, by org: kept for the org they were read for, cleared by any later failure, refusal or end of the sign-in, and read only while the tree is shown. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class OrgMarksReadingTest {
    @get:Rule val compose = createComposeRule()

    private class Node(val answers: Map<String, MutableList<MarksRead>>) : OrgMarks {
        val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
        override fun read(org: String): MarksRead {
            asked += org
            val script = answers.getValue(org)
            return if (script.size > 1) script.removeAt(0) else script.single()
        }
    }

    private fun ready(org: String, vararg units: String) = MarksRead.Ready(org, units.toSet())
    private fun node(vararg answers: Pair<String, List<MarksRead>>) = Node(answers.associate { (org, list) -> org to list.toMutableList() })

    @Composable private fun Marks(source: OrgMarks?, orgs: List<String>, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext) {
        val marks = rememberOrgMarks(source, orgs, reads)
        Text(orgs.joinToString("|") { org -> "$org:${marks[org].orEmpty().sorted().joinToString(",")}" }, Modifier.testTag("marks"))
    }

    private fun show(source: OrgMarks?, orgs: List<String> = listOf("acme", "globex"), owner: LifecycleOwner? = null) = compose.setContent {
        val body = @Composable { InboxTheme { Marks(source, orgs) } }
        if (owner == null) body() else CompositionLocalProvider(LocalLifecycleOwner provides owner) { body() }
    }

    private fun lifecycleOwner(state: Lifecycle.State = Lifecycle.State.RESUMED) = object : LifecycleOwner {
        val registry = LifecycleRegistry(this).also { it.currentState = state }
        override val lifecycle: Lifecycle get() = registry
    }

    private fun assertMarks(text: String) = compose.onNodeWithTag("marks").assertTextEquals(text)
    private fun later() { compose.mainClock.advanceTimeBy(31_000); compose.waitForIdle() }

    @Test fun marksAreKeptForTheOrgTheyWereReadForAndTheSameUnitIdInAnotherOrgIsAnotherUnit() {
        show(node("acme" to listOf(ready("acme", "dev")), "globex" to listOf(ready("globex"))))
        compose.waitForIdle()
        assertMarks("acme:dev|globex:")
    }

    @Test fun anAnswerForAnotherOrgThanTheOneAskedIsNotShownAtAll() {
        show(node("acme" to listOf(ready("globex", "dev")), "globex" to listOf(ready("globex", "ops"))))
        compose.waitForIdle()
        assertMarks("acme:|globex:ops")
    }

    @Test fun aLaterFailureClearsTheMarksAndTheNextAnswerMarksAgain() {
        show(node("acme" to listOf(ready("acme", "dev"), MarksRead.Failed(Failure.TRANSPORT), ready("acme", "dev", "ops")), "globex" to listOf(ready("globex"))))
        compose.waitForIdle()
        assertMarks("acme:dev|globex:")
        later(); assertMarks("acme:|globex:")
        later(); assertMarks("acme:dev,ops|globex:")
    }

    @Test fun aLaterRefusalClearsTheMarksOfThatOrgAndStopsThatOrgOnly() {
        val node = node("acme" to listOf(ready("acme", "dev"), MarksRead.Denied), "globex" to listOf(ready("globex", "ops")))
        show(node)
        compose.waitForIdle()
        later(); assertMarks("acme:|globex:ops")
        later(); later()
        assertEquals(2, node.asked.count { it == "acme" })
        assertTrue(node.asked.count { it == "globex" } >= 4)
    }

    @Test fun theEndOfTheSignInClearsEveryOrgAndStopsEveryOrgForGood() {
        val owner = lifecycleOwner()
        val node = node("acme" to listOf(ready("acme", "dev"), MarksRead.Failed(Failure.NOT_ADMITTED)), "globex" to listOf(ready("globex", "ops")))
        show(node, owner = owner)
        compose.waitForIdle()
        assertMarks("acme:dev|globex:ops")
        later(); assertMarks("acme:|globex:")
        val asked = node.asked.size
        // The page goes to the background and comes back, and the clock moves past the interval: nothing is asked.
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.waitForIdle()
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        later(); later()
        assertEquals(asked, node.asked.size)
        assertMarks("acme:|globex:")
    }

    @Test fun nothingIsReadInTheBackgroundAndTheReadsGoOnWhenTheTreeIsShownAgain() {
        val owner = lifecycleOwner(Lifecycle.State.CREATED)
        val node = node("acme" to listOf(ready("acme", "dev")), "globex" to listOf(ready("globex")))
        show(node, owner = owner)
        compose.waitForIdle(); later(); later()
        assertEquals(emptyList<String>(), node.asked)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertMarks("acme:dev|globex:")
        assertEquals(setOf("acme", "globex"), node.asked.toSet())
    }

    @Test fun everyOrgIsReadAgainEveryThirtySeconds() {
        val node = node("acme" to listOf(ready("acme")), "globex" to listOf(ready("globex")))
        show(node)
        compose.waitForIdle()
        assertEquals(2, node.asked.size)
        later()
        assertEquals(4, node.asked.size)
    }

    @Test fun aPageWithNoSourceOrNoOrgAsksNothing() {
        val node = node("acme" to listOf(ready("acme")))
        show(null)
        compose.waitForIdle(); later()
        assertMarks("acme:|globex:")
        assertEquals(emptyList<String>(), node.asked)
    }

    @Test fun theMarksOfASourceThatWasReplacedAreDroppedAtOnceAndNotKeptUntilTheNewOneAnswers() {
        val started = CountDownLatch(1); val release = CountDownLatch(1)
        val old = OrgMarks { org -> ready(org, "old") }
        val fresh = OrgMarks { org -> started.countDown(); check(release.await(10, TimeUnit.SECONDS)); ready(org, "new") }
        var source: OrgMarks by mutableStateOf(old)
        compose.setContent { InboxTheme { Marks(source, listOf("acme"), Dispatchers.IO) } }
        compose.waitUntil(5000) { compose.onAllNodesWithText("acme:old").fetchSemanticsNodes().isNotEmpty() }
        compose.runOnIdle { source = fresh }
        compose.waitForIdle()
        compose.waitUntil(5000) { started.count == 0L }
        // The new source has not answered: what the old one said is not what is shown.
        assertMarks("acme:")
        release.countDown()
        compose.waitUntil(5000) { compose.onAllNodesWithText("acme:new").fetchSemanticsNodes().isNotEmpty() }
    }

    @Test fun aReadMadeBeforeASwitchOfSourceIsNeverShown() {
        val started = CountDownLatch(1); val release = CountDownLatch(1); val finished = CountDownLatch(1)
        val old = OrgMarks { org -> started.countDown(); try { check(release.await(10, TimeUnit.SECONDS)); ready(org, "old") } finally { finished.countDown() } }
        val fresh = OrgMarks { org -> ready(org, "new") }
        var source: OrgMarks by mutableStateOf(old)
        compose.setContent { InboxTheme { Marks(source, listOf("acme"), Dispatchers.IO) } }
        assertTrue(started.await(5, TimeUnit.SECONDS))
        compose.runOnIdle { source = fresh }
        compose.waitUntil(5000) { compose.onAllNodesWithText("acme:new").fetchSemanticsNodes().isNotEmpty() }
        release.countDown()
        assertTrue(finished.await(5, TimeUnit.SECONDS))
        compose.waitForIdle()
        assertMarks("acme:new")
    }
}
