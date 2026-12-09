package agency.android.settings.members

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*
import agency.android.client.organization.members.*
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

private fun people(org: String, vararg ids: String) =
    OrgPeople(org, ids.map { OrgMember(it, it, MemberRole.MEMBER, null, false, null, emptyList()) }, emptyList(), emptyList())

private class Node(vararg scripts: Pair<String, List<MembersRead>>) : OrgMembersSource {
    private val answers = scripts.associate { (org, list) -> org to list.toMutableList() }
    val asked = java.util.Collections.synchronizedList(mutableListOf<String>())
    override fun read(org: String): MembersRead {
        asked += org
        val script = answers.getValue(org)
        return if (script.size > 1) script.removeAt(0) else script.single()
    }
}

private class Orgs(private val source: OrgMembersSource?, vararg ids: String) : Organizations {
    override val account = "owner"
    override val isGuest = false
    override val organizations = ids.map { OrganizationRef(it, it.uppercase()) }
    override val members = source
    override fun chart(org: String) = ChartRead.Unsupported
}

/** What the answers of the orgs make, as one reading that is whole only when no read failed. */
class MembersReadingPureTest {
    private fun reading(vararg answers: Pair<String, MembersRead>) = membersReadingOf(answers.toList())

    @Test fun noFailureMakesAWholeReadAndARefusedOrgIsNotInIt() {
        val whole = reading("a" to MembersRead.Ready(people("a", "x")), "b" to MembersRead.Denied, "c" to MembersRead.Ready(people("c")))
        assertEquals(Reading.Complete(listOf(people("a", "x"), people("c"))), whole)
        assertEquals(Reading.Complete(emptyList<OrgPeople>()), reading("a" to MembersRead.Denied))
        assertEquals(Reading.Complete(emptyList<OrgPeople>()), reading())
    }

    @Test fun aFailureKeepsTheReadFromBeingWholeAndNamesTheOrg() {
        val part = reading("a" to MembersRead.Ready(people("a", "x")), "b" to MembersRead.Failed(Failure.TRANSPORT))
        assertTrue(part is Reading.Partial)
        assertEquals(listOf("b"), (part as Reading.Partial).missing.map { it.part })
        assertEquals(listOf(people("a", "x")), part.readSoFar)
        val none = reading("a" to MembersRead.Failed(Failure.TRANSPORT), "b" to MembersRead.Denied)
        assertTrue(none is Reading.Unreadable)
        assertEquals(listOf("a"), (none as Reading.Unreadable).failures.map { it.part })
    }

    @Test fun theReadOfEveryOrgIsMadeAndANodeThatDoesNotServeThemMakesAnEmptyOne() = runBlocking {
        val node = Node("a" to listOf(MembersRead.Ready(people("a", "x"))), "b" to listOf(MembersRead.Denied))
        val answer = readMembers { Orgs(node, "a", "b") }
        assertEquals(Reading.Complete(listOf(people("a", "x"))), answer.reading)
        assertEquals(mapOf("a" to "A", "b" to "B"), answer.orgNames)
        assertFalse(answer.isEnded)
        assertEquals(setOf("a", "b"), node.asked.toSet())
        assertEquals(Reading.Complete(emptyList<OrgPeople>()), readMembers { Orgs(null, "a") }.reading)
    }

    @Test fun aSignInEndInAnOrgsReadOrInTheLoadEndsTheReads() = runBlocking {
        val node = Node("a" to listOf(MembersRead.Ready(people("a"))), "b" to listOf(MembersRead.Failed(Failure.NOT_ADMITTED)))
        val answer = readMembers { Orgs(node, "a", "b") }
        assertTrue(answer.isEnded)
        assertTrue(answer.reading is Reading.Partial)
        val load = readMembers { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertTrue(load.isEnded)
        assertTrue(load.reading is Reading.Unreadable)
        assertFalse(readMembers { throw NodeFailure(Failure.TRANSPORT) }.isEnded)
    }
}

/** The people of the orgs are read when the settings are shown and read again when the app returns to them; never in the background, and for the session that asked. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MembersReadingTest {
    @get:Rule val compose = createComposeRule()

    @Composable private fun Show(session: Any, load: () -> Organizations, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext) {
        val members = rememberMembers(session, load, reads)
        val text = when (val reading = members.reading) {
            Reading.Loading -> "loading"
            is Reading.Complete -> "whole:" + reading.value.joinToString("|") { "${it.org}=${it.members.size}" }
            is Reading.Partial -> "part"
            is Reading.Unreadable -> "failed"
        }
        Text(text, Modifier.testTag("reading"))
        retry = members.retry
    }
    private var retry: () -> Unit = {}

    private fun lifecycleOwner(state: Lifecycle.State = Lifecycle.State.RESUMED) = object : LifecycleOwner {
        val registry = LifecycleRegistry(this).also { it.currentState = state }
        override val lifecycle: Lifecycle get() = registry
    }
    private fun show(owner: LifecycleOwner, session: () -> Any, reads: kotlin.coroutines.CoroutineContext = EmptyCoroutineContext, load: () -> Organizations) = compose.setContent {
        CompositionLocalProvider(LocalLifecycleOwner provides owner) { InboxTheme { Show(session(), load, reads) } }
    }
    private fun assertReading(text: String) = compose.onNodeWithTag("reading").assertTextEquals(text)

    @Test fun theOrgsAreReadWhenShownAndAgainWhenTheAppReturnsButNotWhileItIsAway() {
        val node = Node("a" to listOf(MembersRead.Ready(people("a", "x"))))
        val owner = lifecycleOwner()
        show(owner, { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("whole:a=1")
        assertEquals(1, node.asked.size)
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals("no polling while it is shown", 1, node.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.mainClock.advanceTimeBy(600_000); compose.waitForIdle()
        assertEquals("nothing in the background", 1, node.asked.size)
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertEquals("read again on return", 2, node.asked.size)
    }

    @Test fun theReadForAnOrgAsksThatOrgAndNoOtherAndEachOrgKeepsItsOwnPeople() {
        val node = Node("a" to listOf(MembersRead.Ready(people("a", "x"))), "b" to listOf(MembersRead.Ready(people("b", "y", "z"))))
        show(lifecycleOwner(), { "s1" }) { Orgs(node, "a", "b") }
        compose.waitForIdle()
        assertReading("whole:a=1|b=2")
        assertEquals(listOf("a", "b"), node.asked.sorted())
    }

    @Test fun aRefusalAfterAnAnswerTakesTheOrgAwayOnTheNextRead() {
        val node = Node("a" to listOf(MembersRead.Ready(people("a", "x")), MembersRead.Denied))
        val owner = lifecycleOwner()
        show(owner, { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("whole:a=1")
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertReading("whole:")
    }

    @Test fun aSignInEndStopsTheReadsForGoodAcrossTheBackground() {
        val node = Node("a" to listOf(MembersRead.Failed(Failure.NOT_ADMITTED)))
        val owner = lifecycleOwner()
        show(owner, { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.CREATED }
        compose.runOnIdle { owner.registry.currentState = Lifecycle.State.RESUMED }
        compose.waitForIdle()
        assertEquals(1, node.asked.size)
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("failed")
        assertEquals("a retry does not ask again after the sign-in ended", 1, node.asked.size)
    }

    @Test fun aRetryReadsAgainAfterAFailure() {
        val node = Node("a" to listOf(MembersRead.Failed(Failure.TRANSPORT), MembersRead.Ready(people("a", "x", "y"))))
        show(lifecycleOwner(), { "s1" }) { Orgs(node, "a") }
        compose.waitForIdle()
        assertReading("failed")
        compose.runOnIdle { retry() }
        compose.waitForIdle()
        assertReading("whole:a=2")
        assertEquals(2, node.asked.size)
    }

    @Test fun anotherSessionStartsAnewAndTheOldOnesAnswerIsNeverShown() {
        val old = Node("a" to listOf(MembersRead.Ready(people("a", "x"))))
        val fresh = Node("a" to listOf(MembersRead.Ready(people("a", "p", "q", "r"))))
        var session by mutableStateOf("s1")
        show(lifecycleOwner(), { session }) { Orgs(if (session == "s1") old else fresh, "a") }
        compose.waitForIdle()
        assertReading("whole:a=1")
        compose.runOnIdle { session = "s2" }
        compose.waitForIdle()
        assertReading("whole:a=3")
        assertEquals(1, old.asked.size)
    }

    @Test fun theAnswerOfAnotherSessionIsNeverShownWhileTheNewOnesReadIsStillPending() {
        val manual = agency.android.settings.ManualReads()
        val old = Node("a" to listOf(MembersRead.Ready(people("a", "x"))))
        val fresh = Node("a" to listOf(MembersRead.Ready(people("a", "p", "q"))))
        var session by mutableStateOf("s1")
        show(lifecycleOwner(), { session }, manual.context) { if (session == "s1") Orgs(old, "a") else Orgs(fresh, "a") }
        compose.waitForIdle(); manual.runAll(); compose.waitForIdle()
        assertReading("whole:a=1")
        compose.runOnIdle { session = "s2" }
        compose.waitForIdle()
        assertReading("loading")
        manual.runAll(); compose.waitForIdle()
        assertReading("whole:a=2")
    }
}
