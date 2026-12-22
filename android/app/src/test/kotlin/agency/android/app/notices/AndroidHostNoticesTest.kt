package agency.android.app.notices

import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.admission.credentials.KeptCredential
import agency.android.client.node.NodeAddress
import android.content.Context
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** What a sign-in keeps for the job, and that a disconnect takes all of it away: the files and the job. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class AndroidHostNoticesTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val events = mutableListOf<String>()
    private val schedule = object : NoticeScheduling {
        override fun start(context: Context) { events += "start" }
        override fun stop(context: Context) { events += "stop" }
    }
    private var kept: KeptCredential? = null
    private var unreadable = false
    private val credentials = object : CredentialStore {
        override fun read(address: NodeAddress): KeptCredential? { if (unreadable) throw CredentialUnavailable(); return kept }
        override fun write(credential: KeptCredential) { kept = credential }
        override fun remove(address: NodeAddress) { kept = null }
    }
    private val notices = AndroidHostNotices(context, { credentials }, schedule) { it.run() }
    private val home = File(noticeFolder(context), "home")
    private val told = File(noticeFolder(context), "told.json")

    @Test fun aSignInKeepsTheOriginAndOnlyTheOriginAndStartsTheJob() {
        notices.signedIn("https://node.example")
        assertEquals("https://node.example", home.readText())
        assertEquals(listOf("start"), events)
        assertEquals(listOf("home"), noticeFolder(context).list()!!.toList())
    }

    @Test fun aDisconnectRemovesBothFilesAndStopsTheJob() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        assertTrue(told.exists())
        notices.signedOut()
        assertFalse(home.exists())
        assertFalse(told.exists())
        assertEquals(listOf("start", "stop"), events)
    }

    @Test fun aSignInToAnotherHomeForgetsWhatWasToldOfTheFirst() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        notices.signedIn("https://other.example")
        assertFalse(told.exists())
        assertEquals("https://other.example", home.readText())
    }

    @Test fun aSignInToTheSameHomeKeepsWhatWasTold() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        notices.signedIn("https://node.example")
        assertTrue(told.exists())
    }

    private fun keep(origin: String) { kept = KeptCredential(NodeAddress.parse(origin), "alice", "token-1") }

    @Test fun aKeptHomeIsTheOriginOfTheNoticesWhenItsSignInIsStillKept() {
        notices.signedIn("https://node.example")
        keep("https://node.example")
        assertEquals("https://node.example", notices.keptHome())
        assertTrue(home.exists())
    }

    @Test fun withNoFilesOfTheNoticesThereIsNoKeptHome() {
        keep("https://node.example")
        assertNull(notices.keptHome())
    }

    @Test fun aHomeWhoseSignInIsGoneIsNotAKeptHomeAndItsFilesAreRemoved() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        assertNull(notices.keptHome())
        assertFalse(home.exists())
        assertFalse(told.exists())
        assertEquals(listOf("start", "stop"), events)
    }

    @Test fun aSignInThatCannotBeReadNowIsNotAGoneOneAndTheFilesStay() {
        notices.signedIn("https://node.example")
        keep("https://node.example")
        unreadable = true
        assertNull(notices.keptHome())
        assertTrue(home.exists())
        assertEquals(listOf("start"), events)
    }
}
