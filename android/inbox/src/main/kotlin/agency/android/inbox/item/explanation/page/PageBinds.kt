package agency.android.inbox.item.explanation.page

import android.content.Context
import android.content.ServiceConnection
import java.util.concurrent.Executors

internal object PageBinds {
    private val unbinds = Executors.newSingleThreadExecutor { work ->
        Thread(work, "page-unbind").apply { isDaemon = true }
    }

    /** Let the system release each connection in order without holding the page's caller. */
    fun unbind(context: Context, link: ServiceConnection) {
        unbinds.execute {
            try {
                context.unbindService(link)
            } catch (_: IllegalArgumentException) {
                // The connection was not bound.
            }
        }
    }
}
