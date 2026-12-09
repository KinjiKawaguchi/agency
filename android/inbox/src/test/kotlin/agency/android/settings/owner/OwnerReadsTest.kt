package agency.android.settings.owner

import agency.android.settings.ManualReads

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The shared reads of the owner's rows, with a kind of answer of their own: a word for each org. */
private class Words(vararg scripts: Pair<String, List<OwnerRead<String>>>) {
    private val answers = scripts.associate { (org, list) -> org to list.toMutableList() }
    val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
    fun read(org: String): OwnerRead<String> {
        asked += org
        val script = answers.getValue(org)
        return if (script.size > 1) script.removeAt(0) else script.single()
    }
}

private class Orgs(vararg ids: String) : Organizations {
    override val account = "owner"
    override val isGuest = false
    override val organizations = ids.map { OrganizationRef(it, it.uppercase()) }
    override fun chart(org: String) = ChartRead.Unsupported
}

class OwnerReadingPureTest {
    @Test fun noFailureMakesAWholeReadAndARefusedOrgIsNotInIt() {
        assertEquals(Reading.Complete(listOf("x", "z")), ownerReadingOf(listOf("a" to OwnerRead.Ready("x"), "b" to OwnerRead.Denied, "c" to OwnerRead.Ready("z"))))
        assertEquals(Reading.Complete(emptyList<String>()), ownerReadingOf(listOf<Pair<String, OwnerRead<String>>>("a" to OwnerRead.Denied)))
        assertEquals(Reading.Complete(emptyList<String>()), ownerReadingOf(emptyList<Pair<String, OwnerRead<String>>>()))
    }

    @Test fun aFailureKeepsTheReadFromBeingWholeAndNamesTheOrg() {
        val part = ownerReadingOf(listOf("a" to OwnerRead.Ready("x"), "b" to OwnerRead.Failed(Failure.TRANSPORT)))
        assertTrue(part is Reading.Partial)
        assertEquals(listOf("b"), (part as Reading.Partial).missing.map { it.part })
        val none = ownerReadingOf(listOf<Pair<String, OwnerRead<String>>>("a" to OwnerRead.Failed(Failure.TRANSPORT), "b" to OwnerRead.Denied))
        assertTrue(none is Reading.Unreadable)
        assertEquals(listOf("a"), (none as Reading.Unreadable).failures.map { it.part })
    }

    @Test fun everyOrgIsAskedAndAnOrgThatSaysSignInEndedEndsTheReads() = runBlocking {
        val words = Words("a" to listOf(OwnerRead.Ready("x")), "b" to listOf(OwnerRead.Failed(Failure.NOT_ADMITTED)))
        val answer = readOwner<String, Words>({ Orgs("a", "b") }, { words }, { source, org -> source.read(org) })
        assertEquals(setOf("a", "b"), words.asked.toSet())
        assertTrue(answer.isEnded)
        assertSame(words, answer.source)
        assertEquals(mapOf("a" to "A", "b" to "B"), answer.orgNames)
        assertTrue(readOwner<String, Words>({ throw NodeFailure(Failure.NOT_ADMITTED) }, { null }, { _, _ -> OwnerRead.Denied }).isEnded)
        assertFalse(readOwner<String, Words>({ throw NodeFailure(Failure.TRANSPORT) }, { null }, { _, _ -> OwnerRead.Denied }).isEnded)
        assertEquals(Reading.Complete(emptyList<String>()), readOwner<String, Words>({ Orgs("a") }, { null }, { _, _ -> OwnerRead.Denied }).reading)
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class OwnerReadsTest {
    @get:Rule val compose = createComposeRule()
    private var retry: () -> Unit = {}
    private var end: () -> Unit = {}

    @Composable private fun Show(session: Any, load: () -> Organizations, words: Words, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext) {
        val owner = rememberOwnerReads<String, Words>(session, load, { words }, { source, org -> source.read(org) }, reads)
        Text(when (val reading = owner.reading) {
            Reading.Loading -> "loading"
            is Reading.Complete -> "whole:" + reading.value.joinToString("|")
            is Reading.Partial -> "part"
            is Reading.Unreadable -> "failed"
        } + if (owner.isEnded) ":ended" else "", Modifier.testTag("reading"))
        retry = owner.retry
        end = owner.end
    }
    private fun lifecycleOwner() = object : LifecycleOwner {
        val registry = LifecycleRegistry(this).also { it.currentState = Lifecycle.State.RESUMED }
        override val lifecycle: Lifecycle get() = registry
    }
    private fun show(owner: LifecycleOwner, session: () -> Any, words: () -> Words, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext, load: () -> Organizations) =
        compose.setContent { CompositionLocalProvider(LocalLifecycleOwner provides owner) { InboxTheme { Show(session(), load, words(), reads) } } }
    private fun assertReading(text: String) = compose.onNodeWithTag("reading").assertTextEquals(text)

    @Test fun theOrgsAreReadWhenShownAndAgainOnReturnNeverPolledNorInTheBackground() {
        val words = Words("a" to listOf(OwnerRead.Ready("x")))
        val owner = lifecycleOwner()
        show(owner, { "s1" }, { words }) { Orgs("a") }
        compose.waitForIdle()
        assertReading("whole:x")
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals(1, words.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals(1, words.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertEquals(2, words.asked.size)
    }

    @Test fun aSignInEndSaidByALaterReadStopsTheReadsForGoodAndARetryAsksNothing() {
        val words = Words("a" to listOf(OwnerRead.Ready("x")))
        val owner = lifecycleOwner()
        show(owner, { "s1" }, { words }) { Orgs("a") }
        compose.waitForIdle()
        assertReading("whole:x")
        compose.runOnIdle { end() }
        compose.waitForIdle()
        assertReading("whole:x:ended")
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("whole:x:ended")
        assertEquals(1, words.asked.size)
    }

    @Test fun aSignInEndFoundByARetryStaysFailedAndAsksNoMore() {
        val words = Words("a" to listOf(OwnerRead.Failed(Failure.NOT_ADMITTED)))
        show(lifecycleOwner(), { "s1" }, { words }) { Orgs("a") }
        compose.waitForIdle()
        assertReading("failed:ended")
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("failed:ended")
        assertEquals(1, words.asked.size)
    }

    @Test fun aRetryReadsAgainAfterAFailure() {
        val words = Words("a" to listOf(OwnerRead.Failed(Failure.TRANSPORT), OwnerRead.Ready("y")))
        show(lifecycleOwner(), { "s1" }, { words }) { Orgs("a") }
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("whole:y")
    }

    @Test fun theAnswerOfAnotherSessionIsNeverShownWhileTheNewOnesReadIsStillPending() {
        val manual = ManualReads()
        val old = Words("a" to listOf(OwnerRead.Ready("x")))
        val fresh = Words("a" to listOf(OwnerRead.Ready("p")))
        var session by mutableStateOf("s1")
        show(lifecycleOwner(), { session }, { if (session == "s1") old else fresh }, manual.context) { Orgs("a") }
        compose.waitForIdle(); manual.runAll(); compose.waitForIdle()
        assertReading("whole:x")
        compose.runOnIdle { session = "s2" }
        compose.waitForIdle()
        assertReading("loading")
        manual.runAll(); compose.waitForIdle()
        assertReading("whole:p")
    }

    @Test fun theEndOfTheSignInOfAnotherSessionDoesNotStopTheNewOnesReads() {
        val ending = Words("a" to listOf(OwnerRead.Failed(Failure.NOT_ADMITTED)))
        val fresh = Words("a" to listOf(OwnerRead.Ready("p")))
        var session by mutableStateOf("s1")
        show(lifecycleOwner(), { session }, { if (session == "s1") ending else fresh }) { Orgs("a") }
        compose.waitForIdle()
        assertReading("failed:ended")
        compose.runOnIdle { session = "s2" }
        compose.waitForIdle()
        assertReading("whole:p")
        assertEquals(1, ending.asked.size)
    }
}
