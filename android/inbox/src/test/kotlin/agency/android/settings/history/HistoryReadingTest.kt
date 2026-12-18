package agency.android.settings.history

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*
import agency.android.client.organization.history.*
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

private fun firstPage(org: String, more: Boolean = false) = HistoryPage(org, emptyList(), more)
private fun version(number: Long) = HistoryEntry(number, true, null, SignatureCheck.VALID, null, true, null, emptyList())
private fun page(org: String, vararg numbers: Long, more: Boolean = false) = HistoryPage(org, numbers.map(::version), more)

private class Node(vararg scripts: Pair<String, List<HistoryRead>>) : OrgHistorySource {
    private val answers = scripts.associate { (org, list) -> org to list.toMutableList() }
    val asked = java.util.Collections.synchronizedList(mutableListOf<Pair<String, Long?>>())
    override fun read(org: String, after: Long?): HistoryRead {
        asked += org to after
        val script = answers.getValue(org)
        return if (script.size > 1) script.removeAt(0) else script.single()
    }
}

private class Orgs(private val source: OrgHistorySource?, vararg ids: String) : Organizations {
    override val account = "owner"
    override val isGuest = false
    override val organizations = ids.map { OrganizationRef(it, it.uppercase()) }
    override val history = source
    override fun chart(org: String) = ChartRead.Unsupported
}

class HistoryReadingPureTest {
    private fun reading(vararg answers: Pair<String, HistoryRead>) = historyReadingOf(answers.toList())

    @Test fun noFailureMakesAWholeReadAndARefusedOrgIsNotInIt() {
        assertEquals(Reading.Complete(listOf(firstPage("a"), firstPage("c"))),
            reading("a" to HistoryRead.Ready(firstPage("a")), "b" to HistoryRead.Denied, "c" to HistoryRead.Ready(firstPage("c"))))
        assertEquals(Reading.Complete(emptyList<HistoryPage>()), reading("a" to HistoryRead.Denied))
        assertEquals(Reading.Complete(emptyList<HistoryPage>()), reading())
    }

    @Test fun aFailureKeepsTheReadFromBeingWholeAndNamesTheOrg() {
        val part = reading("a" to HistoryRead.Ready(firstPage("a")), "b" to HistoryRead.Failed(Failure.TRANSPORT))
        assertTrue(part is Reading.Partial)
        assertEquals(listOf("b"), (part as Reading.Partial).missing.map { it.part })
        val none = reading("a" to HistoryRead.Failed(Failure.TRANSPORT), "b" to HistoryRead.Denied)
        assertTrue(none is Reading.Unreadable)
        assertEquals(listOf("a"), (none as Reading.Unreadable).failures.map { it.part })
    }

    @Test fun everyOrgIsReadFromItsFirstPageAndANodeThatDoesNotServeItMakesAnEmptyOne() = runBlocking {
        val node = Node("a" to listOf(HistoryRead.Ready(firstPage("a"))), "b" to listOf(HistoryRead.Denied))
        val answer = readHistory { Orgs(node, "a", "b") }
        assertEquals(Reading.Complete(listOf(firstPage("a"))), answer.reading)
        assertEquals(mapOf("a" to "A", "b" to "B"), answer.orgNames)
        assertNotNull(answer.source)
        assertFalse(answer.isEnded)
        assertEquals(setOf("a" to null, "b" to null), node.asked.toSet())
        assertEquals(Reading.Complete(emptyList<HistoryPage>()), readHistory { Orgs(null, "a") }.reading)
    }

    @Test fun theWholeHistoryIsReadAPageAfterTheOtherEachAfterTheLastVersionHeldAndJoinedOldestFirst() {
        val node = Node("a" to listOf(HistoryRead.Ready(page("a", 1, 2, more = true)), HistoryRead.Ready(page("a", 3, 4, more = true)), HistoryRead.Ready(page("a", 5))))
        assertEquals(HistoryRead.Ready(page("a", 1, 2, 3, 4, 5)), readWholeHistory(node, "a"))
        assertEquals(listOf("a" to null, "a" to 2L, "a" to 4L), node.asked.toList())
    }

    @Test fun aNodeThatKeepsSayingMoreIsReadAtMostTheMostPages() {
        var asked = 0
        val endless = OrgHistorySource { org, after -> asked++; HistoryRead.Ready(page(org, (after ?: 0) + 1, more = true)) }
        val read = readWholeHistory(endless, "a", mostPages = 3)
        assertEquals(3, asked)
        assertEquals(listOf(1L, 2L, 3L), (read as HistoryRead.Ready).page.entries.map { it.version })
        assertTrue("what was left out is not called the end", read.page.more)
    }

    @Test fun aLaterPageThatDoesNotContinueTheVersionsHeldIsOfAnotherOrgOrIsEmptyFailsTheReadAndNeverReadsAsTheEnd() {
        listOf(page("a", 5), page("b", 3), page("a"), page("a", more = true)).forEach { later ->
            val node = Node("a" to listOf(HistoryRead.Ready(page("a", 1, 2, more = true)), HistoryRead.Ready(later)))
            assertEquals("$later", HistoryRead.Failed(Failure.REJECTED), readWholeHistory(node, "a"))
        }
    }

    @Test fun aLaterPageThatIsRefusedOrFailsIsTheReadsAnswer() {
        listOf(HistoryRead.Denied, HistoryRead.Failed(Failure.NOT_ADMITTED), HistoryRead.Failed(Failure.TRANSPORT)).forEach { later ->
            val node = Node("a" to listOf(HistoryRead.Ready(page("a", 1, more = true)), later))
            assertEquals(later, readWholeHistory(node, "a"))
        }
    }

    @Test fun aSignInEndInALaterPageEndsTheReads() = runBlocking {
        val node = Node("a" to listOf(HistoryRead.Ready(page("a", 1, more = true)), HistoryRead.Failed(Failure.NOT_ADMITTED)))
        val answer = readHistory { Orgs(node, "a") }
        assertTrue(answer.isEnded)
        assertTrue(answer.reading is Reading.Unreadable)
    }

    @Test fun aSignInEndInAnOrgsReadOrInTheLoadEndsTheReads() = runBlocking {
        val node = Node("a" to listOf(HistoryRead.Ready(firstPage("a"))), "b" to listOf(HistoryRead.Failed(Failure.NOT_ADMITTED)))
        assertTrue(readHistory { Orgs(node, "a", "b") }.isEnded)
        val load = readHistory { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertTrue(load.isEnded)
        assertTrue(load.reading is Reading.Unreadable)
        assertFalse(readHistory { throw NodeFailure(Failure.TRANSPORT) }.isEnded)
    }
}

/** The histories are read when the settings are shown and read again when the app returns; never in the background, and for the session that asked. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class HistoryReadingTest {
    @get:Rule val compose = createComposeRule()
    private var retry: () -> Unit = {}

    @Composable private fun Show(session: Any, load: () -> Organizations, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext) {
        val history = rememberHistory(session, load, reads)
        val text = when (val reading = history.reading) {
            Reading.Loading -> "loading"
            is Reading.Complete -> "whole:" + reading.value.joinToString("|") { it.org }
            is Reading.Partial -> "part"
            is Reading.Unreadable -> "failed"
        }
        Text(text, Modifier.testTag("reading"))
        retry = history.retry
    }
    private fun lifecycleOwner() = object : LifecycleOwner {
        val registry = LifecycleRegistry(this).also { it.currentState = Lifecycle.State.RESUMED }
        override val lifecycle: Lifecycle get() = registry
    }
    private fun show(owner: LifecycleOwner, session: () -> Any, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext, load: () -> Organizations) = compose.setContent {
        CompositionLocalProvider(LocalLifecycleOwner provides owner) { InboxTheme { Show(session(), load, reads) } }
    }
    private fun assertReading(text: String) = compose.onNodeWithTag("reading").assertTextEquals(text)

    @Test fun theOrgsAreReadWhenShownAndAgainWhenTheAppReturnsButNotWhileItIsAway() {
        val node = Node("a" to listOf(HistoryRead.Ready(firstPage("a"))))
        val owner = lifecycleOwner()
        show(owner, { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("whole:a")
        assertEquals("the read starts at the first page: no page after any version", listOf("a" to null), node.asked.toList())
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals("no polling while it is shown", 1, node.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals("nothing in the background", 1, node.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertEquals("read again on return", 2, node.asked.size)
    }

    @Test fun aSignInEndStopsTheReadsForGoodAcrossTheBackground() {
        val node = Node("a" to listOf(HistoryRead.Failed(Failure.NOT_ADMITTED)))
        val owner = lifecycleOwner()
        show(owner, { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("failed")
        assertEquals(1, node.asked.size)
    }

    @Test fun aRetryReadsAgainAfterAFailure() {
        val node = Node("a" to listOf(HistoryRead.Failed(Failure.TRANSPORT), HistoryRead.Ready(firstPage("a"))))
        show(lifecycleOwner(), { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("whole:a")
        assertEquals(2, node.asked.size)
    }

    @Test fun anotherSessionStartsAnewAndTheOldOnesAnswerIsNeverShown() {
        val old = Node("a" to listOf(HistoryRead.Ready(firstPage("a"))))
        val fresh = Node("b" to listOf(HistoryRead.Ready(firstPage("b"))))
        var session by mutableStateOf("s1")
        show(lifecycleOwner(), { session }) { if (session == "s1") Orgs(old, "a") else Orgs(fresh, "b") }
        compose.waitForIdle()
        assertReading("whole:a")
        compose.runOnIdle { session = "s2" }
        compose.waitForIdle()
        assertReading("whole:b")
        assertEquals(1, old.asked.size)
    }

    @Test fun theAnswerOfAnotherSessionIsNeverShownWhileTheNewOnesReadIsStillPending() {
        val manual = agency.android.settings.ManualReads()
        val old = Node("a" to listOf(HistoryRead.Ready(firstPage("a"))))
        val fresh = Node("b" to listOf(HistoryRead.Ready(firstPage("b"))))
        var session by mutableStateOf("s1")
        show(lifecycleOwner(), { session }, manual.context) { if (session == "s1") Orgs(old, "a") else Orgs(fresh, "b") }
        compose.waitForIdle(); manual.runAll(); compose.waitForIdle()
        assertReading("whole:a")
        compose.runOnIdle { session = "s2" }
        compose.waitForIdle()
        assertReading("loading")
        manual.runAll(); compose.waitForIdle()
        assertReading("whole:b")
    }
}
