package agency.android.inbox.item.explanation.page

import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Handler
import android.os.Looper
import java.util.concurrent.Executors

/** The binds and releases of the pages' connections. The system can hold the caller of either for long, so one worker makes them, in the order they were asked for: a release always follows its own bind. */
internal object PageBinds {
    private val worker = Executors.newSingleThreadExecutor { work ->
        Thread(work, "page-binds").apply { isDaemon = true }
    }

    /** Ask the system for a connection without holding the page's caller. [onRefused] is called on the main thread when the system does not take the bind; the connection is still the caller's to release. */
    fun bind(context: Context, service: Intent, link: ServiceConnection, onRefused: () -> Unit) {
        worker.execute {
            val isTaken = try {
                context.bindService(service, link, Context.BIND_AUTO_CREATE)
            } catch (_: RuntimeException) {
                // Not allowed, or the system could not be asked: either way there is no host for this page.
                false
            }
            if (!isTaken) Handler(Looper.getMainLooper()).post(onRefused)
        }
    }

    /** Let the system release each connection in order without holding the page's caller. */
    fun unbind(context: Context, link: ServiceConnection) {
        worker.execute {
            try {
                context.unbindService(link)
            } catch (_: IllegalArgumentException) {
                // The connection was not bound.
            }
        }
    }
}
