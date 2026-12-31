package agency.android.inbox.item.explanation.page

import android.content.ComponentName
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.ServiceConnection
import android.hardware.display.DisplayManager
import android.os.Binder
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Messenger
import android.view.Display
import android.view.SurfaceView
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

private const val WAIT_SECONDS = 5L

/** One bind as the system answers it: it is held until [letGo], and then gives [reply]. */
private class HeldBind(private val reply: () -> Boolean) {
    private val gate = CountDownLatch(1)
    private val entered = CountDownLatch(1)

    fun letGo() = gate.countDown()
    fun awaitEntered() = assertTrue("the system was not asked to bind", entered.await(WAIT_SECONDS, TimeUnit.SECONDS))
    fun answer(): Boolean {
        entered.countDown()
        gate.await(WAIT_SECONDS, TimeUnit.SECONDS)
        return reply()
    }
}

/** The system's side of the binds: like the platform, it keeps a connection from the bind to its release, whatever the bind answered. */
private class BindingSystem(private val binds: List<HeldBind>) : ContextWrapper(RuntimeEnvironment.getApplication()) {
    val calls = CopyOnWriteArrayList<String>()
    val links = CopyOnWriteArrayList<ServiceConnection>()
    val kept = CopyOnWriteArrayList<ServiceConnection>()
    val threads = CopyOnWriteArrayList<Thread>()

    override fun bindService(service: Intent, conn: ServiceConnection, flags: Int): Boolean {
        val number = links.size
        threads += Thread.currentThread()
        links += conn
        try {
            return binds[number].answer()
        } finally {
            kept += conn
            calls += "bind $number"
        }
    }

    override fun unbindService(conn: ServiceConnection) {
        require(kept.remove(conn)) { "not bound" }
        calls += "release ${links.indexOf(conn)}"
    }
}

private class HostEnd {
    val received = mutableListOf<Int>()
    val binder: IBinder = Messenger(Handler(Looper.getMainLooper()) { received += it.what; true }).binder
}

private class WindowedSurface(context: Context) : SurfaceView(context) {
    private val token = Binder()

    init {
        layout(0, 0, 300, 200)
    }

    @Deprecated("Deprecated in Java")
    override fun getHostToken(): IBinder = token
    override fun getDisplay(): Display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageSessionBindTest {
    private val held = mutableListOf<HeldBind>()
    private val hostName = ComponentName("app", "host")

    private class OpenedPage(val session: PageSession, val ends: List<PageUnavailable?>)

    private fun bind(reply: () -> Boolean = { true }) = HeldBind(reply).also { held += it }

    private fun open(system: BindingSystem): OpenedPage {
        val ends = CopyOnWriteArrayList<PageUnavailable?>()
        val session = PageSession(system, onWord = {}, onEnded = { ends += it })
        session.open(WindowedSurface(RuntimeEnvironment.getApplication()), PageContent("<p>page</p>", "fallback", emptyList()))
        return OpenedPage(session, ends)
    }

    /** Returns when the worker has done everything asked of it so far. */
    private fun awaitWorker() {
        val done = CountDownLatch(1)
        val marker = object : ContextWrapper(null) {
            override fun unbindService(conn: ServiceConnection) = done.countDown()
        }
        PageBinds.unbind(marker, object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName, service: IBinder) = Unit
            override fun onServiceDisconnected(name: ComponentName) = Unit
        })
        assertTrue("the worker did not get through its work", done.await(WAIT_SECONDS, TimeUnit.SECONDS))
    }

    private fun idleMain() = shadowOf(Looper.getMainLooper()).idle()

    /** The worker's results reach the main thread, and what the main thread asks for in answer is done. */
    private fun settle() {
        awaitWorker()
        idleMain()
        awaitWorker()
    }

    @After
    fun letEverythingGo() {
        held.forEach(HeldBind::letGo)
        settle()
    }

    @Test
    fun `open returns while the system is still binding`() {
        val slow = bind()
        val system = BindingSystem(listOf(slow))

        open(system)

        slow.awaitEntered()
        assertEquals("open waited for the bind", emptyList<String>(), system.calls)
        assertNotSame(Looper.getMainLooper().thread, system.threads.single())
    }

    @Test
    fun `a page closed before its bind has run is not left bound`() {
        val ahead = bind()
        val system = BindingSystem(listOf(ahead, bind().apply { letGo() }))
        val first = open(system)
        ahead.awaitEntered()
        val page = open(system)

        page.session.close()
        assertEquals("the bind of the closed page is still waiting", 1, system.links.size)
        ahead.letGo()
        settle()

        assertEquals("only the page ahead stays bound", listOf(system.links[0]), system.kept)
        assertEquals(emptyList<PageUnavailable?>(), first.ends + page.ends)
    }

    @Test
    fun `a page closed while the system is binding is released after the bind and never started`() {
        val slow = bind()
        val system = BindingSystem(listOf(slow))
        val page = open(system)
        slow.awaitEntered()

        page.session.close()
        slow.letGo()
        settle()
        val host = HostEnd()
        system.links.single().onServiceConnected(hostName, host.binder)
        idleMain()

        assertEquals(listOf("bind 0", "release 0"), system.calls)
        assertEquals(emptyList<ServiceConnection>(), system.kept)
        assertEquals(emptyList<Int>(), host.received)
        assertEquals(emptyList<PageUnavailable?>(), page.ends)
    }

    @Test
    fun `a bind the system refuses ends the page once on the main thread and is released`() = refusedBy { false }

    @Test
    fun `a bind that is not allowed ends the page once and the worker goes on`() = refusedBy { throw SecurityException("not allowed") }

    @Test
    fun `a bind the system fails to answer ends the page once and the worker goes on`() = refusedBy { throw IllegalStateException("no answer") }

    private fun refusedBy(reply: () -> Boolean) {
        val refused = bind(reply).apply { letGo() }
        val system = BindingSystem(listOf(refused, bind().apply { letGo() }))
        val page = open(system)

        awaitWorker()
        assertEquals("the end was not left to the main thread", emptyList<PageUnavailable?>(), page.ends)
        settle()
        assertEquals("the refusal ends the page", listOf(PageUnavailable.NO_SURFACE), page.ends)
        system.links[0].onNullBinding(hostName)
        page.session.close()
        settle()

        assertEquals("the page ends once", listOf(PageUnavailable.NO_SURFACE), page.ends)
        assertEquals(listOf("bind 0", "release 0"), system.calls)
        val next = open(system)
        settle()
        assertEquals(emptyList<PageUnavailable?>(), next.ends)
        assertEquals(listOf(system.links[1]), system.kept)
        assertSame("the worker was lost", system.threads[0], system.threads[1])
    }

    @Test
    fun `a page opened again at once is not touched by the late answers of the one before`() {
        val late = bind { false }
        val system = BindingSystem(listOf(late, bind().apply { letGo() }))
        val old = open(system)
        late.awaitEntered()
        old.session.close()
        val new = open(system)

        late.letGo()
        settle()
        val oldHost = HostEnd()
        system.links[0].onServiceConnected(hostName, oldHost.binder)
        system.links[0].onServiceDisconnected(hostName)
        settle()

        assertEquals(listOf("bind 0", "release 0", "bind 1"), system.calls)
        assertEquals("the new page's connection is kept", listOf(system.links[1]), system.kept)
        assertEquals("the old page's late answers end nothing", emptyList<PageUnavailable?>(), old.ends + new.ends)
        val newHost = HostEnd()
        system.links[1].onServiceConnected(hostName, newHost.binder)
        idleMain()
        assertEquals(emptyList<Int>(), oldHost.received)
        assertEquals(listOf(PageMessages.START), newHost.received)
    }

    @Test
    fun `the page is started by the connection and not by the bind's answer`() {
        val system = BindingSystem(listOf(bind().apply { letGo() }))
        val page = open(system)
        val host = HostEnd()
        settle()
        assertEquals(listOf("bind 0"), system.calls)
        assertEquals("started before the connection", emptyList<Int>(), host.received)

        system.links.single().onServiceConnected(hostName, host.binder)
        idleMain()
        assertEquals(listOf(PageMessages.START), host.received)

        page.session.close()
        settle()
        assertEquals(listOf(PageMessages.START, PageMessages.STOP), host.received)
        assertEquals(emptyList<ServiceConnection>(), system.kept)
    }
}
