package agency.android.app.notices

import agency.android.app.FakeNode
import agency.android.app.admission.HomeNode
import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.admission.credentials.KeptCredential
import agency.android.client.node.NodeAddress
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.DeviceRequest
import agency.android.client.pairing.OrgDevices
import android.content.Context
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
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

    @Test fun theJobsRunMakesNoNoticeOfAKindTurnedOffOnThisDevice() {
        val address = NodeAddress.parse("https://node.example")
        val signedIn = object : CredentialStore {
            override fun read(address: NodeAddress) = KeptCredential(address, "alice", "token-1")
            override fun write(credential: KeptCredential) = error("a run never writes the sign-in")
            override fun remove(address: NodeAddress) = error("a run never removes the sign-in")
        }
        val node = FakeNode()
        val posted = mutableListOf<Notice>()
        fun run() = noticeRun(context, signedIn, { _, _ -> node }, { posted += it }).run()
        fun waiting(id: String) = DeviceList(listOf(OrgDevices("acme", emptyList())), listOf(DeviceRequest("key", id, "123456", "Pixel", "hardware")))
        noticeHomeFile(context).write(address.origin)
        run()
        node.devices = waiting("d-1")
        run()
        assertEquals(listOf("device/d-1"), posted.map { it.tag })
        noticeKindsFile(context).set(NoticeKind.DEVICE, false)
        node.devices = waiting("d-2")
        run()
        assertEquals("the job reads what is turned off", listOf("device/d-1"), posted.map { it.tag })
    }

    /** A node whose inbox answers only once it is let go, so that something else can be tried while a run is under way. */
    private fun heldNode(entered: CountDownLatch, release: CountDownLatch, node: FakeNode) = object : HomeNode by node {
        override fun inbox() = node.inbox().also { entered.countDown(); assertTrue(release.await(10, TimeUnit.SECONDS)) }
    }

    private val signedInAlice = object : CredentialStore {
        override fun read(address: NodeAddress) = KeptCredential(address, "alice", "token-1")
        override fun write(credential: KeptCredential) = error("a run never writes the sign-in")
        override fun remove(address: NodeAddress) = error("a run never removes the sign-in")
    }

    @Test fun aDisconnectDuringARunLeavesNoRecordBehind() {
        noticeHomeFile(context).write("https://node.example")
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val node = heldNode(entered, release, FakeNode())
        val run = thread { noticeRun(context, signedInAlice, { _, _ -> node }, {}).run() }
        assertTrue(entered.await(10, TimeUnit.SECONDS))
        val disconnect = thread { notices.signedOut() }
        disconnect.join(500)
        release.countDown()
        run.join(10_000)
        disconnect.join(10_000)
        assertFalse(home.exists())
        assertFalse(told.exists())
    }

    @Test fun twoRunsAtOnceTellOneThingOnce() {
        noticeHomeFile(context).write("https://node.example")
        val node = FakeNode()
        val posted = mutableListOf<Notice>()
        noticeRun(context, signedInAlice, { _, _ -> node }, {}).run()
        node.devices = DeviceList(listOf(OrgDevices("acme", emptyList())), listOf(DeviceRequest("key", "d-1", "123456", "Pixel", "hardware")))
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val held = heldNode(entered, release, node)
        val first = thread { noticeRun(context, signedInAlice, { _, _ -> held }, { synchronized(posted) { posted += it } }).run() }
        assertTrue(entered.await(10, TimeUnit.SECONDS))
        val second = thread { noticeRun(context, signedInAlice, { _, _ -> node }, { synchronized(posted) { posted += it } }).run() }
        second.join(500)
        release.countDown()
        first.join(10_000)
        second.join(10_000)
        assertEquals(listOf("device/d-1"), posted.map { it.tag })
    }

    @Test fun aSignInKeepsTheOriginAndOnlyTheOriginAndStartsTheJob() {
        notices.signedIn("https://node.example")
        assertEquals("https://node.example", home.readText())
        assertEquals(listOf("start"), events)
        assertEquals(listOf("home"), noticeFolder(context).list()!!.toList())
    }

    @Test fun aDisconnectRemovesBothFilesAndStopsTheJob() {
        notices.signedIn("https://node.example")
        toldFiles(context).write(Told("alice", setOf("acme/app/r-1"), emptySet(), emptyMap()))
        noticeKindsFile(context).set(NoticeKind.REPLY, false)
        alwaysOnFile(context).set(true)
        assertTrue(told.exists())
        notices.signedOut()
        assertFalse(home.exists())
        assertFalse(told.exists())
        assertEquals("a kind turned off stays off for the next sign-in", NoticeKind.entries.toSet() - NoticeKind.REPLY, noticeKindsFile(context).on())
        assertFalse("the always-connected mode ends with the sign-in", alwaysOnFile(context).isOn())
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
