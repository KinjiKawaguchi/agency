package agency.android.app.notices

import agency.android.app.FakeNode
import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.admission.credentials.KeptCredential
import agency.android.client.node.Failure
import agency.android.client.node.NodeAddress
import agency.android.client.node.NodeFailure
import android.app.Application
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import java.io.File
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/**
 * The always-connected mode on a locked phone (agency#5262): it reads with the sign-in it holds, writes it to no file, and holds none once the mode ends, the node refuses
 * it, or the app starts anew.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class AlwaysOnLockedTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val token = "token-kept-in-memory-only"
    private var isLocked = false
    private var isBroken = false
    private val node = FakeNode()
    private val scheduled = mutableListOf<() -> Unit>()

    private val kept = object : CredentialStore {
        override fun read(address: NodeAddress): KeptCredential {
            if (isLocked || isBroken) throw CredentialUnavailable()
            return KeptCredential(address, "alice", token)
        }
        override fun write(credential: KeptCredential) = error("the mode never writes the sign-in")
        override fun remove(address: NodeAddress) = error("the mode never removes the sign-in")
    }

    private fun begin(): AlwaysOnService {
        alwaysOnFile(context).set(true)
        noticeHomeFile(context).write("https://node.example")
        val service = Robolectric.buildService(AlwaysOnService::class.java).create().get()
        service.every = { _, action -> scheduled += action; AutoCloseable {} }
        service.kept = { kept }
        service.read = { context, credentials -> noticeRun(context, credentials, { _, _ -> node }, {}).run() }
        service.onStartCommand(Intent(context, AlwaysOnService::class.java), 0, 1)
        return service
    }

    private fun lock(isNowLocked: Boolean) {
        isLocked = isNowLocked
        shadowOf(context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager).setIsDeviceLocked(isNowLocked)
    }

    /** How many times one run of the mode read the node. */
    private fun readsOfOneRun(run: () -> Unit): Int {
        val before = node.reads
        run()
        return node.reads - before
    }

    private fun filesHolding(text: String): List<File> =
        context.dataDir.walk().filter { it.isFile && it.readBytes().toString(Charsets.ISO_8859_1).contains(text) }.toList()

    @Test fun whileLockedItReadsWithTheHeldSignInAndWritesItToNoFile() {
        begin()
        assertEquals(1, readsOfOneRun(scheduled.single()))
        lock(true)
        assertEquals(1, readsOfOneRun(scheduled.single()))
        assertTrue("the run wrote its record", toldFiles(context).read() != null)
        assertTrue("the search reaches the files of the notices", filesHolding("node.example").isNotEmpty())
        assertEquals(emptyList<File>(), filesHolding(token))
    }

    @Test fun onceTheModeEndsNothingIsHeld() {
        val service = begin()
        scheduled.single()()
        service.onDestroy()
        lock(true)
        assertEquals("a run still under way has no sign-in", 0, readsOfOneRun(scheduled.single()))
    }

    @Test fun aNewStartOnALockedPhoneReadsNothingUntilItIsUnlocked() {
        lock(true)
        begin()
        assertEquals(0, readsOfOneRun(scheduled.single()))
        lock(false)
        assertEquals(1, readsOfOneRun(scheduled.single()))
    }

    /** The service asks the device whether it is locked: one that always answered "locked" would read here with the held sign-in. */
    @Test fun onAnUnlockedPhoneAKeptSignInThatDoesNotOpenReadsNothing() {
        begin()
        assertEquals(1, readsOfOneRun(scheduled.single()))
        isBroken = true
        assertEquals(0, readsOfOneRun(scheduled.single()))
    }

    @Test fun aSignInTheNodeRefusesIsForgotten() {
        begin()
        scheduled.single()()
        lock(true)
        node.onInbox = { throw NodeFailure(Failure.NOT_ADMITTED) }
        assertEquals(1, readsOfOneRun(scheduled.single()))
        node.onInbox = null
        assertEquals(0, readsOfOneRun(scheduled.single()))
    }

    @Test fun aReadThatFailsForAnotherReasonKeepsIt() {
        begin()
        scheduled.single()()
        lock(true)
        node.onInbox = { throw NodeFailure(Failure.TRANSPORT) }
        scheduled.single()()
        node.onInbox = null
        assertEquals(1, readsOfOneRun(scheduled.single()))
    }
}
