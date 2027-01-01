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
import android.os.Message
import android.os.Messenger
import android.view.Display
import android.view.SurfaceView
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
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
    private val told = Semaphore(0)

    private fun tell(call: String) {
        calls += call
        told.release()
    }

    /** Returns when the system has been through [count] calls, of whichever pages. */
    fun awaitCalls(count: Int) {
        while (calls.size < count) assertTrue("only $calls of $count calls", told.tryAcquire(WAIT_SECONDS, TimeUnit.SECONDS))
    }

    override fun bindService(service: Intent, conn: ServiceConnection, flags: Int): Boolean {
        val number = links.size
        threads += Thread.currentThread()
        links += conn
        try {
            return binds[number].answer()
        } finally {
            kept += conn
            tell("bind $number")
        }
    }

    override fun unbindService(conn: ServiceConnection) {
        require(kept.remove(conn)) { "not bound" }
        tell("release ${links.indexOf(conn)}")
    }
}

private class HostEnd {
    val received = mutableListOf<Int>()
    private var app: Messenger? = null
    val binder: IBinder = Messenger(Handler(Looper.getMainLooper()) { received += it.what; app = it.replyTo ?: app; true }).binder

    fun say(what: Int) = checkNotNull(app).send(Message.obtain(null, what))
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

    private class OpenedPage(val session: PageSession, val ends: List<PageUnavailable?>, val endedOn: List<Thread>)

    private fun bind(reply: () -> Boolean = { true }) = HeldBind(reply).also { held += it }

    private fun open(system: BindingSystem): OpenedPage {
        val ends = CopyOnWriteArrayList<PageUnavailable?>()
        val endedOn = CopyOnWriteArrayList<Thread>()
        val session = PageSession(system, onWord = {}, onEnded = { ends += it; endedOn += Thread.currentThread() })
        session.open(WindowedSurface(RuntimeEnvironment.getApplication()), PageContent("<p>page</p>", "fallback", emptyList()))
        return OpenedPage(session, ends, endedOn)
    }

    private fun idleMain() = shadowOf(Looper.getMainLooper()).idle()

    /** Runs the main thread until the page has ended: the worker leaves the end to it right after the system's answer. */
    private fun awaitEnd(page: OpenedPage) {
        val latest = System.nanoTime() + TimeUnit.SECONDS.toNanos(WAIT_SECONDS)
        while (page.ends.isEmpty()) {
            assertTrue("the page did not end", System.nanoTime() < latest)
            Thread.sleep(5)
            idleMain()
        }
    }

    @After
    fun letEverythingGo() {
        held.forEach(HeldBind::letGo)
        idleMain()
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
    fun `a page closed at once is not left bound while the bind of another page hangs`() {
        val ahead = bind()
        val system = BindingSystem(listOf(ahead, bind().apply { letGo() }))
        val first = open(system)
        ahead.awaitEntered()
        val page = open(system)

        page.session.close()
        system.awaitCalls(2)
        assertEquals("the closed page waited for the one that hangs", listOf("bind 1", "release 1"), system.calls)
        ahead.letGo()
        system.awaitCalls(3)
        idleMain()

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
        system.awaitCalls(2)
        idleMain()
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
    fun `a bind that is not allowed ends the page once and the next page is bound`() = refusedBy { throw SecurityException("not allowed") }

    @Test
    fun `a bind the system fails to answer ends the page once and the next page is bound`() = refusedBy { throw IllegalStateException("no answer") }

    private fun refusedBy(reply: () -> Boolean) {
        val refused = bind(reply).apply { letGo() }
        val system = BindingSystem(listOf(refused, bind().apply { letGo() }))
        val page = open(system)

        awaitEnd(page)
        assertEquals("the refusal ends the page", listOf(PageUnavailable.NO_SURFACE), page.ends)
        assertEquals("the end was not left to the main thread", listOf(Looper.getMainLooper().thread), page.endedOn)
        system.links[0].onNullBinding(hostName)
        page.session.close()
        system.awaitCalls(2)
        idleMain()

        assertEquals("the page ends once", listOf(PageUnavailable.NO_SURFACE), page.ends)
        assertEquals(listOf("bind 0", "release 0"), system.calls)
        val next = open(system)
        system.awaitCalls(3)
        idleMain()
        assertEquals(emptyList<PageUnavailable?>(), next.ends)
        assertEquals(listOf(system.links[1]), system.kept)
    }

    @Test
    fun `a page opened again at once is not touched by the late answers of the one before`() {
        val late = bind { false }
        val system = BindingSystem(listOf(late, bind().apply { letGo() }))
        val old = open(system)
        late.awaitEntered()
        old.session.close()
        val new = open(system)
        system.awaitCalls(1)

        late.letGo()
        system.awaitCalls(3)
        idleMain()
        val oldHost = HostEnd()
        system.links[0].onServiceConnected(hostName, oldHost.binder)
        system.links[0].onServiceDisconnected(hostName)
        idleMain()

        assertEquals(listOf("bind 1", "bind 0", "release 0"), system.calls)
        assertEquals("the new page's connection is kept", listOf(system.links[1]), system.kept)
        assertEquals("the old page's late answers end nothing", emptyList<PageUnavailable?>(), old.ends + new.ends)
        val newHost = HostEnd()
        system.links[1].onServiceConnected(hostName, newHost.binder)
        idleMain()
        assertEquals(emptyList<Int>(), oldHost.received)
        assertEquals(listOf(PageMessages.START), newHost.received)
    }

    /** A page that its host has started, and the host's end of it. */
    private fun started(system: BindingSystem): Pair<OpenedPage, HostEnd> {
        val page = open(system)
        val host = HostEnd()
        system.awaitCalls(1)
        system.links.single().onServiceConnected(hostName, host.binder)
        idleMain()
        assertEquals(listOf(PageMessages.START), host.received)
        return page to host
    }

    @Test
    fun `a page that ends for want of a surface has told its host to stop`() {
        val system = BindingSystem(listOf(bind().apply { letGo() }))
        val (page, host) = started(system)

        host.say(PageMessages.SURFACE)
        idleMain()

        assertEquals(listOf(PageUnavailable.NO_SURFACE), page.ends)
        assertEquals(listOf(PageMessages.START, PageMessages.STOP), host.received)
        system.awaitCalls(2)
        page.session.close()
        idleMain()
        assertEquals("the host is told once", listOf(PageMessages.START, PageMessages.STOP), host.received)
    }

    @Test
    fun `a page that its host ended sends no stop, which the next page there would take for its own`() {
        val system = BindingSystem(listOf(bind().apply { letGo() }))
        val (page, host) = started(system)

        host.say(PageMessages.ENDED)
        idleMain()

        assertEquals(1, page.ends.size)
        assertEquals(listOf(PageMessages.START), host.received)
        system.awaitCalls(2)
        assertEquals(listOf("bind 0", "release 0"), system.calls)
    }

    @Test
    fun `the page is started by the connection and not by the bind's answer`() {
        val system = BindingSystem(listOf(bind().apply { letGo() }))
        val page = open(system)
        val host = HostEnd()
        system.awaitCalls(1)
        idleMain()
        assertEquals(listOf("bind 0"), system.calls)
        assertEquals("started before the connection", emptyList<Int>(), host.received)

        system.links.single().onServiceConnected(hostName, host.binder)
        idleMain()
        assertEquals(listOf(PageMessages.START), host.received)

        page.session.close()
        system.awaitCalls(2)
        idleMain()
        assertEquals(listOf(PageMessages.START, PageMessages.STOP), host.received)
        assertEquals(emptyList<ServiceConnection>(), system.kept)
    }
}
