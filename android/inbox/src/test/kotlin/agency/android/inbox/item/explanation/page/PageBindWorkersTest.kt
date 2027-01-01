package agency.android.inbox.item.explanation.page

import android.content.ComponentName
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.ServiceConnection
import android.os.IBinder
import android.os.Looper
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** Each connection has a worker of its own: what the system does not answer for one page holds no other page. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageBindWorkersTest {
    private class Link(val name: String) : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) = Unit
        override fun onServiceDisconnected(name: ComponentName) = Unit
    }

    /** A system that tells each call it was asked, and answers those of [heldBind] and [heldRelease] only once [answer] is open. */
    private class System(private val heldBind: Link? = null, private val heldRelease: Link? = null, private val takes: Boolean = true) : ContextWrapper(RuntimeEnvironment.getApplication()) {
        val asked = LinkedBlockingQueue<String>()
        val answered = LinkedBlockingQueue<String>()
        val answer = CountDownLatch(1)
        @Volatile var releasedBy: Thread? = null

        override fun bindService(service: Intent, link: ServiceConnection, flags: Int): Boolean {
            tell("bind", link as Link, isHeld = link === heldBind)
            return takes
        }

        override fun unbindService(link: ServiceConnection) {
            releasedBy = Thread.currentThread()
            tell("release", link as Link, isHeld = link === heldRelease)
        }

        private fun tell(call: String, link: Link, isHeld: Boolean) {
            asked.add("$call ${link.name}")
            if (isHeld) answer.await()
            answered.add("$call ${link.name}")
        }
    }

    private val first = Link("first")
    private val second = Link("second")
    private var system: System? = null

    private fun start(system: System): System = system.also { this.system = it }

    private fun Context.open(link: Link, onRefused: () -> Unit = {}) = PageBinds.bind(this, Intent(), link, onRefused)

    private fun LinkedBlockingQueue<String>.next(): String? = poll(WAIT_SECONDS, TimeUnit.SECONDS)

    @After
    fun letTheHeldCallsEnd() {
        system?.answer?.countDown()
    }

    @Test
    fun `a bind that hangs does not hold the bind of a later page`() {
        val system = start(System(heldBind = first))
        system.open(first)
        assertEquals("bind first", system.asked.next())
        system.open(second)
        assertEquals("bind second", system.answered.next())
    }

    @Test
    fun `a release that hangs does not hold the bind of a later page`() {
        val system = start(System(heldRelease = first))
        system.open(first)
        assertEquals("bind first", system.answered.next())
        PageBinds.unbind(system, first)
        system.open(second)
        assertEquals("bind second", system.answered.next())
    }

    @Test
    fun `a release waits for the bind of its own connection`() {
        val system = start(System(heldBind = first))
        system.open(first)
        assertEquals("bind first", system.asked.next())
        PageBinds.unbind(system, first)
        // Another page is opened and let go in the meantime, and the release of the first one is still not asked for.
        system.open(second)
        PageBinds.unbind(system, second)
        assertEquals(listOf("bind second", "release second"), listOf(system.answered.next(), system.answered.next()))
        assertEquals(listOf("bind second", "release second"), listOf(system.asked.next(), system.asked.next()))
        assertNull(system.asked.poll())
        system.answer.countDown()
        assertEquals(listOf("bind first", "release first"), listOf(system.answered.next(), system.answered.next()))
    }

    @Test
    fun `the worker of a connection ends once it is released`() {
        val system = start(System())
        system.open(first)
        PageBinds.unbind(system, first)
        assertEquals(listOf("bind first", "release first"), listOf(system.answered.next(), system.answered.next()))
        val worker = checkNotNull(system.releasedBy)
        worker.join(TimeUnit.SECONDS.toMillis(WAIT_SECONDS))
        assertFalse(worker.isAlive)
    }

    @Test
    fun `a refused bind is told on the main thread while another page hangs`() {
        val system = start(System(heldBind = first, takes = false))
        var toldOn: Thread? = null
        system.open(first)
        system.open(second) { toldOn = Thread.currentThread() }
        assertEquals("bind second", system.answered.next())
        PageBinds.unbind(system, second)
        assertEquals("release second", system.answered.next())
        assertNull(toldOn)
        shadowOf(Looper.getMainLooper()).idle()
        assertSame(Looper.getMainLooper().thread, toldOn)
        assertTrue(system.answer.count == 1L)
    }

    private companion object {
        const val WAIT_SECONDS = 10L
    }
}
