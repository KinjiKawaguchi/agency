package agency.android.inbox.item.explanation

import agency.android.inbox.item.explanation.page.PageContent
import agency.android.inbox.item.explanation.page.PageSession
import agency.android.inbox.item.explanation.page.PageUnavailable
import agency.android.inbox.item.explanation.page.PageWord
import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.SurfaceView
import android.view.ViewGroup
import android.widget.FrameLayout
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** An activity that holds one surface view, the place a page is drawn in. */
class PageSurfaceActivity : Activity() {
    lateinit var surface: SurfaceView
        private set

    override fun onCreate(savedInstanceState: android.os.Bundle?) {
        super.onCreate(savedInstanceState)
        surface = SurfaceView(this)
        setContentView(FrameLayout(this).apply { addView(surface, ViewGroup.LayoutParams(SURFACE_WIDTH, SURFACE_HEIGHT)) })
    }

    companion object {
        const val SURFACE_WIDTH = 600
        const val SURFACE_HEIGHT = 800
    }
}

/** What one page did when it was drawn by the host that ships, in its own process, through the app's side of the bind. */
internal class ServiceOutcome(val outcome: Outcome, val longestStallMillis: Long, val ended: PageUnavailable?, val words: List<PageWord>)

/**
 * Draws pages through [PageSession] into one surface view of [PageSurfaceActivity], the way a screen of the app will. A page counts as having run when the relay said it was drawn, or, for a
 * page that hangs or eats memory, when the host ended it; while it ran, the app's own thread is timed, since the process boundary is what keeps a hung page off it.
 */
internal class ServiceRun(private val instrumentation: Instrumentation) {
    private val main = Handler(Looper.getMainLooper())
    private val activity: PageSurfaceActivity = instrumentation.startActivitySync(
        Intent(instrumentation.targetContext, PageSurfaceActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
    ) as PageSurfaceActivity

    fun finish() = activity.finish()

    fun run(page: String, settleMillis: Long, mayEndByItself: Boolean, counted: (List<String>) -> Outcome): ServiceOutcome {
        val words = java.util.Collections.synchronizedList(mutableListOf<PageWord>())
        val drawnOrEnded = CountDownLatch(1)
        var reason: PageUnavailable? = null
        var isEnded = false
        var session: PageSession? = null
        val stall = StallTimer(main).also { it.start() }
        main.post {
            val opened = PageSession(instrumentation.targetContext, { word -> words += word; if (word == PageWord.DRAWN) drawnOrEnded.countDown() },
                { why -> reason = why; isEnded = true; drawnOrEnded.countDown() })
            session = opened
            opened.open(activity.surface, PageContent(page, "the page was not drawn", emptyList()))
        }
        drawnOrEnded.await(25, TimeUnit.SECONDS)
        Thread.sleep(settleMillis)
        main.post { session?.close() }
        // A page that moves or hangs may never finish loading: the host ended it, or the relay was ready and the page's own document never said it was drawn.
        val hasRun = PageWord.DRAWN in words || (mayEndByItself && ((isEnded && reason == null) || PageWord.READY in words))
        val seen = "words " + words.joinToString(",") { it.name.lowercase() } + if (isEnded) " ended" else ""
        val says = if (hasRun) listOf("ran", seen) else listOf("not-run", seen)
        return ServiceOutcome(counted(says), stall.stop(), reason, words.toList())
    }
}

/** Times the app's main thread: a message every few milliseconds, and the longest gap between two of them. */
private class StallTimer(private val main: Handler) {
    @Volatile private var isRunning = true
    @Volatile private var longest = 0L
    private var last = SystemClock.uptimeMillis()
    private val tick = object : Runnable {
        override fun run() {
            val now = SystemClock.uptimeMillis()
            longest = maxOf(longest, now - last - INTERVAL)
            last = now
            if (isRunning) main.postDelayed(this, INTERVAL)
        }
    }

    fun start() {
        main.post { last = SystemClock.uptimeMillis(); tick.run() }
    }

    fun stop(): Long {
        isRunning = false
        return longest
    }

    private companion object {
        const val INTERVAL = 10L
    }
}
