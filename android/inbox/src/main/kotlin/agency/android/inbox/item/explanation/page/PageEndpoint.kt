package agency.android.inbox.item.explanation.page

import android.os.Bundle
import android.os.IBinder
import android.os.Message
import android.os.Messenger
import android.os.Parcelable
import android.os.RemoteException
import android.view.View

/** The one view that draws a page, as the endpoint uses it. */
internal interface HostedPage {
    val view: View
    fun start()
    fun draw(content: PageContent)
    fun destroy()
}

/** Where a page is drawn in the app's window: the surface the host's view is shown on. */
internal interface Embedding {
    /** Shows [view] at the given size and returns what the app needs to put it in its window, or null when it cannot be shown. */
    fun show(view: View, width: Int, height: Int): Parcelable?
    fun release()
}

/** What the endpoint needs from the process around it, so that its decisions can be tested without a web view. */
internal class PageEnvironment(
    val isProcessPrepared: () -> Boolean,
    val features: () -> HostFeatures,
    val isProxyApplied: () -> Boolean,
    val newHost: (onWord: (PageWord) -> Unit, onNews: (PageNews) -> Unit, onEnded: () -> Unit) -> HostedPage,
    val newEmbedding: (displayId: Int, hostToken: IBinder) -> Embedding?,
    /** Runs the first off the main thread and gives its result to the second on the main thread. */
    val readInBackground: (read: () -> PageContent?, then: (PageContent?) -> Unit) -> Unit,
    val later: (delayMillis: Long, action: () -> Unit) -> Unit,
)

/** How long a page waits for the proxy override to be reported before it ends. */
internal const val PROXY_WAIT_MILLIS = 5_000L

/**
 * What the host does for one page, in the process that draws it: it takes the messages of the app (and nobody else's), checks the gate, shows the host's view on the surface the app gave, gives
 * the relay its page once the relay says it is ready, and tells the app what the relay says and when the page ends. It draws one page and then is finished; the next page has a new endpoint.
 */
internal class PageEndpoint(private val ownUid: Int, private val environment: PageEnvironment) {
    private enum class Phase { IDLE, WAITING_FOR_PROXY, RUNNING, FINISHED }

    private var phase = Phase.IDLE
    private var reply: Messenger? = null
    private var request: PageStart? = null
    private var host: HostedPage? = null
    private var embedding: Embedding? = null
    private var content: PageContent? = null
    private var isRelayReady = false
    private var isDrawnWordSent = false
    private val newsSent = mutableSetOf<PageNewsWord>()

    fun handle(message: Message) {
        if (!isFromThisApp(message.sendingUid, ownUid)) return
        when (message.what) {
            PageMessages.START -> onStart(message)
            PageMessages.STOP -> teardown()
            else -> Unit
        }
    }

    /** The page is over: this endpoint takes no more messages, and the next page needs a new one. */
    val isFinished: Boolean get() = phase == Phase.FINISHED

    /** The proxy override was reported applied. */
    fun proxyApplied() {
        if (phase != Phase.WAITING_FOR_PROXY) return
        request?.let(::begin)
    }

    /** The app is gone or the service ends: the page ends with it. */
    fun stop() = teardown()

    private fun onStart(message: Message) {
        val parsed = parseStart(message.data)
        if (phase != Phase.IDLE) {
            parsed?.content?.close()
            return
        }
        reply = message.replyTo
        val start = parsed ?: return finish(PageUnavailable.BAD_REQUEST)
        request = start
        if (!environment.isProcessPrepared()) return finish(PageUnavailable.NO_OWN_STORAGE)
        when (val gate = gateOf(environment.features(), environment.isProxyApplied(), isRelayReady = false)) {
            PageGate.Open -> begin(start)
            is PageGate.Closed -> when {
                gate.reason == PageUnavailable.RELAY_NOT_READY -> begin(start)
                gate.reason == PageUnavailable.PROXY_NOT_APPLIED -> waitForProxy()
                else -> finish(gate.reason)
            }
        }
    }

    private fun waitForProxy() {
        phase = Phase.WAITING_FOR_PROXY
        environment.later(PROXY_WAIT_MILLIS) { if (phase == Phase.WAITING_FOR_PROXY) finish(PageUnavailable.PROXY_NOT_APPLIED) }
    }

    private fun begin(start: PageStart) {
        phase = Phase.RUNNING
        val surface = environment.newEmbedding(start.displayId, start.hostToken)?.also { embedding = it } ?: return finish(PageUnavailable.NO_SURFACE)
        val hosted = environment.newHost(::onWord, ::onNews, ::onHostEnded).also { host = it }
        val shown = surface.show(hosted.view, start.width, start.height) ?: return finish(PageUnavailable.NO_SURFACE)
        send(PageMessages.SURFACE, 0, Bundle().apply { putParcelable(PageMessages.PACKAGE, shown) })
        hosted.start()
        environment.readInBackground({ android.os.ParcelFileDescriptor.AutoCloseInputStream(start.content).use(::readContent) }, ::onContent)
    }

    private fun onContent(read: PageContent?) {
        if (phase != Phase.RUNNING) return
        content = read ?: return finish(PageUnavailable.BAD_REQUEST)
        drawIfReady()
    }

    private fun onWord(word: PageWord) {
        if (phase != Phase.RUNNING) return
        when (word) {
            PageWord.READY -> {
                if (!isRelayReady) send(PageMessages.WORD, word.ordinal)
                isRelayReady = true
                drawIfReady()
            }
            PageWord.DRAWN -> if (!isDrawnWordSent) {
                isDrawnWordSent = true
                send(PageMessages.WORD, word.ordinal)
            }
            else -> send(PageMessages.WORD, word.ordinal)
        }
    }

    /**
     * A word about the page counts only once the page is drawn, and each of the two only once: the relay says each once, so a second is not the relay's. What it is about goes to the app as
     * it came, and the app reads it again.
     */
    private fun onNews(news: PageNews) {
        if (phase != Phase.RUNNING || !isDrawnWordSent || news.word in newsSent) return
        newsSent += news.word
        send(PageMessages.NEWS, news.word.ordinal, Bundle().apply { putString(PageMessages.ABOUT, news.text) })
    }

    /** The page is drawn once: it is taken out of [content] as it is handed to the host, so a second ready word or a second read finds nothing to draw. */
    private fun drawIfReady() {
        val page = content ?: return
        if (!isRelayReady) return
        val gate = gateOf(environment.features(), environment.isProxyApplied(), isRelayReady = true)
        if (gate is PageGate.Closed) return finish(gate.reason)
        content = null
        host?.draw(page)
    }

    private fun onHostEnded() = finish(null)

    private fun finish(reason: PageUnavailable?) {
        if (phase == Phase.FINISHED) return
        send(PageMessages.ENDED, 0, Bundle().apply { reason?.let { putString(PageMessages.REASON, it.name) } })
        teardown()
    }

    private fun teardown() {
        if (phase == Phase.FINISHED) return
        phase = Phase.FINISHED
        content = null
        host?.destroy()
        embedding?.release()
        request?.content?.close()
    }

    private fun send(what: Int, arg: Int, data: Bundle? = null) {
        val messenger = reply ?: return
        try {
            messenger.send(Message.obtain(null, what, arg, 0).also { message -> data?.let { message.data = it } })
        } catch (_: RemoteException) {
            teardown()
        }
    }
}
