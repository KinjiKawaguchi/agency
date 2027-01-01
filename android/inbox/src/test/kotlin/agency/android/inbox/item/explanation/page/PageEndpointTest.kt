package agency.android.inbox.item.explanation.page

import android.app.Application
import android.os.Binder
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.ParcelFileDescriptor
import android.os.Parcelable
import android.view.View
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** What the host's process does with the messages of the app, with the web view and the surface replaced by stand-ins that record what they are asked. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageEndpointTest {
    private val app: Application = RuntimeEnvironment.getApplication()
    private val own = 10_001
    private val content = PageContent("<p>page</p>", "words", emptyList())

    private class Host(context: Application) : HostedPage {
        override val view = View(context)
        var isStarted = false
        var isDestroyed = false
        val drawn = mutableListOf<PageContent>()
        lateinit var onWord: (PageWord) -> Unit
        lateinit var onNews: (PageNews) -> Unit
        lateinit var onEnded: () -> Unit
        override fun start() { isStarted = true }
        override fun draw(content: PageContent) { drawn += content }
        override fun destroy() { isDestroyed = true }
    }

    private class Surface(private val shown: Parcelable?) : Embedding {
        var isReleased = false
        override fun show(view: View, width: Int, height: Int): Parcelable? = shown
        override fun release() { isReleased = true }
    }

    private val open = HostFeatures(hasDocumentStartScript = true, hasProxyOverride = true, hasWebMessageListener = true, hasRendererProcess = true)
    private var features = open
    private var isPrepared = true
    private var isProxyApplied = true
    private var surface: Surface? = Surface(Bundle())
    private var unreadable = false
    private val hosts = mutableListOf<Host>()
    private val scheduled = mutableListOf<Pair<Long, () -> Unit>>()
    private val replies = mutableListOf<Message>()
    private val reply = Messenger(Handler(Looper.getMainLooper()) { replies += Message.obtain(it); true })
    private val environment = PageEnvironment(
        isProcessPrepared = { isPrepared },
        features = { features },
        isProxyApplied = { isProxyApplied },
        newHost = { onWord, onNews, onEnded -> Host(app).also { it.onWord = onWord; it.onNews = onNews; it.onEnded = onEnded; hosts += it } },
        newEmbedding = { _, _ -> surface },
        readInBackground = { read, then -> then(if (unreadable) null else read()) },
        later = { delay, action -> scheduled += delay to action },
    )
    private val endpoint = PageEndpoint(own, environment)

    private fun start(token: IBinder? = Binder(), sendingUid: Int = own, size: Int = 100, what: Int = PageMessages.START, file: File = pageFile()): ParcelFileDescriptor {
        val pipe = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
        val data = Bundle().apply {
            putInt(PageMessages.DISPLAY, 0)
            token?.let { putBinder(PageMessages.TOKEN, it) }
            putInt(PageMessages.WIDTH, size)
            putInt(PageMessages.HEIGHT, size)
            putParcelable(PageMessages.CONTENT, pipe)
        }
        endpoint.handle(Message.obtain(null, what).also { it.data = data; it.replyTo = reply; it.sendingUid = sendingUid })
        return pipe
    }

    private fun pageFile() = File.createTempFile("page", ".bin").also { writeContent(content, it.outputStream()) }

    private fun heard(): List<Message> {
        shadowOf(Looper.getMainLooper()).idle()
        return replies.toList()
    }

    private fun endedReasons() = heard().filter { it.what == PageMessages.ENDED }.map { it.data.getString(PageMessages.REASON) }

    @Test fun aMessageFromAnotherAppIsIgnored() {
        start(sendingUid = own + 1)
        assertTrue(hosts.isEmpty())
        assertTrue(heard().isEmpty())
        start(what = PageMessages.STOP, sendingUid = own + 1)
        start()
        assertEquals(1, hosts.size)
    }

    @Test fun aWordThatIsNotStartOrStopIsIgnored() {
        for (what in listOf(0, 3, PageMessages.SURFACE, PageMessages.WORD, PageMessages.ENDED, PageMessages.NEWS, -1, 99)) start(what = what)
        assertTrue(hosts.isEmpty())
        assertTrue(heard().isEmpty())
    }

    @Test fun aStartWithoutWhatItNeedsEndsWithABadRequest() {
        start(token = null)
        assertEquals(listOf(PageUnavailable.BAD_REQUEST.name), endedReasons())
        assertTrue(hosts.isEmpty())
    }

    @Test fun aSizeOutOfRangeEndsWithABadRequest() {
        start(size = 0)
        assertEquals(listOf(PageUnavailable.BAD_REQUEST.name), endedReasons())
    }

    @Test fun aClosedGateEndsThePageWithItsReasonAndCreatesNothing() {
        features = open.copy(hasRendererProcess = false)
        start()
        assertEquals(listOf(PageUnavailable.NO_RENDERER_PROCESS.name), endedReasons())
        assertTrue(hosts.isEmpty())
    }

    @Test fun aProcessWithoutItsOwnStorageEndsThePage() {
        isPrepared = false
        start()
        assertEquals(listOf(PageUnavailable.NO_OWN_STORAGE.name), endedReasons())
        assertTrue(hosts.isEmpty())
    }

    @Test fun aProxyNotYetReportedIsWaitedForAndThenThePageGoesOn() {
        isProxyApplied = false
        start()
        assertTrue(hosts.isEmpty())
        assertEquals(listOf(PROXY_WAIT_MILLIS), scheduled.map { it.first })
        isProxyApplied = true
        endpoint.proxyApplied()
        assertEquals(1, hosts.size)
        scheduled.single().second()
        assertTrue(endedReasons().isEmpty())
    }

    @Test fun aProxyThatIsNeverReportedEndsThePage() {
        isProxyApplied = false
        start()
        scheduled.single().second()
        assertEquals(listOf(PageUnavailable.PROXY_NOT_APPLIED.name), endedReasons())
        endpoint.proxyApplied()
        assertTrue(hosts.isEmpty())
    }

    @Test fun thePageIsGivenToTheRelayOnceItIsReadyAndNotBefore() {
        start()
        val host = hosts.single()
        assertTrue(host.isStarted)
        assertTrue(host.drawn.isEmpty())
        host.onWord(PageWord.READY)
        host.onWord(PageWord.READY)
        assertEquals(listOf(content), host.drawn)
    }

    @Test fun aRelayThatIsReadyBeforeTheContentIsReadWaitsForIt() {
        val pending = mutableListOf<() -> Unit>()
        val waiting = PageEnvironment(environment.isProcessPrepared, environment.features, environment.isProxyApplied, environment.newHost, environment.newEmbedding,
            { read, then -> pending += { then(read()) } }, environment.later)
        val point = PageEndpoint(own, waiting)
        val pipe = ParcelFileDescriptor.open(pageFile(), ParcelFileDescriptor.MODE_READ_ONLY)
        point.handle(Message.obtain(null, PageMessages.START).also {
            it.data = Bundle().apply { putInt(PageMessages.DISPLAY, 0); putBinder(PageMessages.TOKEN, Binder()); putInt(PageMessages.WIDTH, 5); putInt(PageMessages.HEIGHT, 5); putParcelable(PageMessages.CONTENT, pipe) }
            it.replyTo = reply; it.sendingUid = own
        })
        hosts.single().onWord(PageWord.READY)
        assertTrue(hosts.single().drawn.isEmpty())
        pending.single()()
        assertEquals(listOf(content), hosts.single().drawn)
    }

    @Test fun contentThatArrivesAfterTheEndIsNotDrawnAndThePipeIsClosed() {
        val pending = mutableListOf<() -> Unit>()
        val waiting = PageEnvironment(environment.isProcessPrepared, environment.features, environment.isProxyApplied, environment.newHost, environment.newEmbedding,
            { read, then -> pending += { then(read()) } }, environment.later)
        val point = PageEndpoint(own, waiting)
        val pipe = ParcelFileDescriptor.open(pageFile(), ParcelFileDescriptor.MODE_READ_ONLY)
        point.handle(Message.obtain(null, PageMessages.START).also {
            it.data = Bundle().apply { putInt(PageMessages.DISPLAY, 0); putBinder(PageMessages.TOKEN, Binder()); putInt(PageMessages.WIDTH, 5); putInt(PageMessages.HEIGHT, 5); putParcelable(PageMessages.CONTENT, pipe) }
            it.replyTo = reply; it.sendingUid = own
        })
        hosts.single().onWord(PageWord.READY)
        point.handle(Message.obtain(null, PageMessages.STOP).also { it.sendingUid = own })
        assertFalse(pipe.fileDescriptor.valid())
        pending.single()()
        assertTrue(hosts.single().drawn.isEmpty())
    }

    @Test fun contentThatWasReadBeforeTheEndButArrivesAfterItIsNotDrawn() {
        val pending = mutableListOf<() -> Unit>()
        val late = PageEnvironment(environment.isProcessPrepared, environment.features, environment.isProxyApplied, environment.newHost, environment.newEmbedding,
            { read, then -> val page = read(); pending += { then(page) } }, environment.later)
        val point = PageEndpoint(own, late)
        val pipe = ParcelFileDescriptor.open(pageFile(), ParcelFileDescriptor.MODE_READ_ONLY)
        point.handle(Message.obtain(null, PageMessages.START).also {
            it.data = Bundle().apply { putInt(PageMessages.DISPLAY, 0); putBinder(PageMessages.TOKEN, Binder()); putInt(PageMessages.WIDTH, 5); putInt(PageMessages.HEIGHT, 5); putParcelable(PageMessages.CONTENT, pipe) }
            it.replyTo = reply; it.sendingUid = own
        })
        hosts.single().onWord(PageWord.READY)
        point.handle(Message.obtain(null, PageMessages.STOP).also { it.sendingUid = own })
        pending.single()()
        assertTrue(hosts.single().drawn.isEmpty())
    }

    @Test fun aMissingProxyOverrideEndsThePageAtOnceAndIsNotWaitedFor() {
        isProxyApplied = false
        features = open.copy(hasProxyOverride = false)
        start()
        assertEquals(listOf(PageUnavailable.NO_PROXY_OVERRIDE.name), endedReasons())
        assertTrue(scheduled.isEmpty())
    }

    @Test fun aWordAfterTheEndSaysNothingToTheApp() {
        start()
        start(what = PageMessages.STOP)
        hosts.single().onWord(PageWord.DRAWN)
        hosts.single().onWord(PageWord.BEAT)
        assertTrue(heard().none { it.what == PageMessages.WORD })
    }

    @Test fun aGateThatClosesBeforeTheDrawEndsThePageWithoutDrawing() {
        start()
        isProxyApplied = false
        hosts.single().onWord(PageWord.READY)
        assertTrue(hosts.single().drawn.isEmpty())
        assertEquals(listOf(PageUnavailable.PROXY_NOT_APPLIED.name), endedReasons())
        assertTrue(hosts.single().isDestroyed)
    }

    @Test fun theRelaysWordsGoToTheAppAndTheReadyAndDrawnOnesOnlyOnce() {
        start()
        val host = hosts.single()
        host.onWord(PageWord.READY)
        host.onWord(PageWord.READY)
        host.onWord(PageWord.DRAWN)
        host.onWord(PageWord.DRAWN)
        host.onWord(PageWord.BEAT)
        host.onWord(PageWord.MOVED)
        val words = heard().filter { it.what == PageMessages.WORD }.map { PageWord.entries[it.arg1] }
        assertEquals(listOf(PageWord.READY, PageWord.DRAWN, PageWord.BEAT, PageWord.MOVED), words)
    }

    @Test fun theWordsAboutThePageGoToTheAppOnlyOnceItIsDrawnAndEachOnlyOnce() {
        start()
        val host = hosts.single()
        host.onWord(PageWord.READY)
        host.onNews(PageNews(PageNewsWord.RECOMMENDS, "early"))
        host.onWord(PageWord.DRAWN)
        host.onNews(PageNews(PageNewsWord.PLACES, "[]"))
        host.onNews(PageNews(PageNewsWord.RECOMMENDS, "ship"))
        host.onNews(PageNews(PageNewsWord.PLACES, "[{}]"))
        host.onNews(PageNews(PageNewsWord.RECOMMENDS, "other"))
        val news = heard().filter { it.what == PageMessages.NEWS }.map { readNewsMessage(it.arg1, it.data) }
        assertEquals(listOf(PageNews(PageNewsWord.PLACES, "[]"), PageNews(PageNewsWord.RECOMMENDS, "ship")), news)
    }

    @Test fun aWordAboutThePageAfterTheEndSaysNothingToTheApp() {
        start()
        hosts.single().onWord(PageWord.READY)
        hosts.single().onWord(PageWord.DRAWN)
        start(what = PageMessages.STOP)
        hosts.single().onNews(PageNews(PageNewsWord.PLACES, "[]"))
        assertTrue(heard().none { it.what == PageMessages.NEWS })
    }

    @Test fun aWordAboutThePageIsReadBackOnlyAsItTravels() {
        val about = Bundle().apply { putString(PageMessages.ABOUT, "ship") }
        assertEquals(PageNews(PageNewsWord.RECOMMENDS, "ship"), readNewsMessage(PageNewsWord.RECOMMENDS.ordinal, about))
        assertNull(readNewsMessage(PageNewsWord.entries.size, about))
        assertNull(readNewsMessage(-1, about))
        assertNull(readNewsMessage(PageNewsWord.PLACES.ordinal, Bundle()))
        assertNull(readNewsMessage(PageNewsWord.PLACES.ordinal, null))
        val long = Bundle().apply { putString(PageMessages.ABOUT, "x".repeat(MOST_NEWS_CHARACTERS)) }
        assertNull(readNewsMessage(PageNewsWord.PLACES.ordinal, long))
    }

    @Test fun theSurfaceIsSentToTheAppBeforeTheRelayIsLoaded() {
        start()
        val sent = heard().single { it.what == PageMessages.SURFACE }
        assertTrue(sent.data.containsKey(PageMessages.PACKAGE))
        assertTrue(hosts.single().isStarted)
    }

    @Test fun aSurfaceThatCannotBeShownEndsThePage() {
        surface = null
        start()
        assertEquals(listOf(PageUnavailable.NO_SURFACE.name), endedReasons())
        surface = Surface(null)
        val second = PageEndpoint(own, environment)
        second.handle(Message.obtain(null, PageMessages.START).also {
            it.data = Bundle().apply { putInt(PageMessages.DISPLAY, 0); putBinder(PageMessages.TOKEN, Binder()); putInt(PageMessages.WIDTH, 5); putInt(PageMessages.HEIGHT, 5); putParcelable(PageMessages.CONTENT, ParcelFileDescriptor.open(pageFile(), ParcelFileDescriptor.MODE_READ_ONLY)) }
            it.replyTo = reply; it.sendingUid = own
        })
        assertEquals(2, endedReasons().size)
        assertTrue(hosts.single().isDestroyed)
    }

    @Test fun contentThatCannotBeReadEndsThePage() {
        unreadable = true
        start()
        assertEquals(listOf(PageUnavailable.BAD_REQUEST.name), endedReasons())
        assertTrue(hosts.single().isDestroyed)
    }

    @Test fun aSecondStartIsIgnoredAndItsPipeIsClosed() {
        start()
        val second = start()
        assertEquals(1, hosts.size)
        assertFalse(second.fileDescriptor.valid())
    }

    @Test fun whenTheHostEndsThePageEndsWithNoReason() {
        start()
        hosts.single().onEnded()
        val message = heard().single { it.what == PageMessages.ENDED }
        assertNull(message.data.getString(PageMessages.REASON))
        assertTrue(hosts.single().isDestroyed)
        assertTrue(surface!!.isReleased)
    }

    @Test fun anEndpointIsFinishedWhenItsPageIsOverHoweverItEnds() {
        assertFalse(endpoint.isFinished)
        start()
        assertFalse(endpoint.isFinished)
        hosts.single().onEnded()
        assertTrue(endpoint.isFinished)
        val stopped = PageEndpoint(own, environment)
        stopped.stop()
        assertTrue(stopped.isFinished)
        features = open.copy(hasRendererProcess = false)
        val closed = PageEndpoint(own, environment)
        closed.handle(Message.obtain(null, PageMessages.START).also {
            it.data = Bundle().apply { putInt(PageMessages.DISPLAY, 0); putBinder(PageMessages.TOKEN, Binder()); putInt(PageMessages.WIDTH, 5); putInt(PageMessages.HEIGHT, 5); putParcelable(PageMessages.CONTENT, ParcelFileDescriptor.open(pageFile(), ParcelFileDescriptor.MODE_READ_ONLY)) }
            it.replyTo = reply; it.sendingUid = own
        })
        assertTrue(closed.isFinished)
    }

    @Test fun aStopAfterThePageHasEndedByItselfChangesNothing() {
        start()
        hosts.single().onEnded()
        val before = heard().map { it.what }
        start(what = PageMessages.STOP)
        assertEquals(before, heard().map { it.what })
        assertTrue(endpoint.isFinished)
    }

    @Test fun stopTearsDownWithoutAnEndedMessage() {
        start()
        start(what = PageMessages.STOP)
        assertTrue(hosts.single().isDestroyed)
        assertTrue(surface!!.isReleased)
        assertTrue(endedReasons().isEmpty())
        hosts.single().onWord(PageWord.READY)
        assertTrue(hosts.single().drawn.isEmpty())
    }
}
