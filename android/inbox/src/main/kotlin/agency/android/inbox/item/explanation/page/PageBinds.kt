package agency.android.inbox.item.explanation.page

import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Handler
import android.os.Looper
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * The binds and releases of the pages' connections. The system can hold the caller of either for long, so a worker makes them away from the page's caller. Each connection has a worker of its
 * own from its bind to its release: a release always follows its own bind, and a call that the system does not answer holds no other page. There is no upper limit of workers, since a page
 * over it would wait for one that hangs; a worker that hangs costs a waiting thread until the system answers.
 */
internal object PageBinds {
    private val workers = ConcurrentHashMap<ServiceConnection, ExecutorService>()

    /** Ask the system for a connection without holding the page's caller. [onRefused] is called on the main thread when the system does not take the bind; the connection is still the caller's to release. */
    fun bind(context: Context, service: Intent, link: ServiceConnection, onRefused: () -> Unit) {
        workers.getOrPut(link, ::newWorker).execute {
            val isTaken = try {
                context.bindService(service, link, Context.BIND_AUTO_CREATE)
            } catch (_: RuntimeException) {
                // Not allowed, or the system could not be asked: either way there is no host for this page.
                false
            }
            if (!isTaken) Handler(Looper.getMainLooper()).post(onRefused)
        }
    }

    /** Let the system release the connection, after its bind, without holding the page's caller. Its worker ends with it. */
    fun unbind(context: Context, link: ServiceConnection) {
        val worker = workers.remove(link) ?: newWorker()
        worker.execute {
            try {
                context.unbindService(link)
            } catch (_: IllegalArgumentException) {
                // The connection was not bound.
            }
        }
        worker.shutdown()
    }

    private fun newWorker(): ExecutorService = Executors.newSingleThreadExecutor { work ->
        Thread(work, "page-binds").apply { isDaemon = true }
    }
}
