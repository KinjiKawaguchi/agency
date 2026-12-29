package agency.android.inbox.item.explanation

import android.os.Handler
import android.os.SystemClock
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * A heartbeat on the app's main looper and a simultaneous one on a thread with no page work.
 * Record actual late intervals, not whole periods. Taking a stack sample is outside both reference sleeps.
 */
internal class StallTimer(private val main: Handler) {
    private val finished = CountDownLatch(1)
    private val delays = mutableListOf<Delay>()
    private val reference = mutableListOf<Delay>()
    private val stacks = mutableMapOf<Long, String>()
    private val observer = Thread(::observe, "page timing control")
    private val tick = Runnable { beat() }
    @Volatile private var due = Long.MAX_VALUE
    private var lastCpu = 0L

    fun measure(block: () -> Unit): ThreadDelay? {
        observer.start()
        val delay: ThreadDelay?
        try {
            main.post(tick)
            block()
        } finally {
            delay = stop()
        }
        return delay
    }

    private fun record(now: Long) {
        val cpu = SystemClock.currentThreadTimeMillis()
        if (now - due >= STALL_LIMIT_MS) delays += Delay(due, now, cpu - lastCpu)
        lastCpu = cpu
    }

    private fun beat() {
        val now = SystemClock.uptimeMillis()
        record(now)
        due = now + INTERVAL
        main.postAtTime(tick, due)
    }

    private fun observe() {
        do {
            val expected = SystemClock.uptimeMillis() + INTERVAL
            val done = finished.await(INTERVAL, TimeUnit.MILLISECONDS)
            val now = SystemClock.uptimeMillis()
            // A missed beat is evidence of a pause. Do not accumulate the ordinary millisecond jitter of a timer.
            if (now - expected >= INTERVAL) reference += Delay(expected, now)
            if (!done) sample(now)
        } while (!done)
    }

    private fun sample(now: Long) {
        val waiting = due
        if (now - waiting < STALL_LIMIT_MS / 2 || waiting in stacks) return
        val thread = main.looper.thread
        val state = thread.state
        val trace = thread.stackTrace.take(16).joinToString(" <- ")
        if (due == waiting) stacks[waiting] = "$state $trace"
    }

    /** Drain the last interval too. An outstanding tick must not disappear just because the page closed. */
    private fun stop(): ThreadDelay? {
        main.post {
            main.removeCallbacks(tick)
            record(SystemClock.uptimeMillis())
            finished.countDown()
        }
        try {
            check(finished.await(25, TimeUnit.SECONDS)) { "main did not close the page: ${main.looper.thread.stackTrace.joinToString()}" }
        } finally {
            finished.countDown()
            observer.join()
        }
        return worstDelay(delays, reference, stacks)
    }

    private companion object {
        const val INTERVAL = 10L
    }
}
