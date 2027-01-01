package agency.android.inbox.item.explanation.page

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.ParcelFileDescriptor
import android.os.Process
import android.os.RemoteException
import android.view.SurfaceControlViewHost
import android.view.SurfaceView
import androidx.annotation.RequiresApi
import java.io.IOException

/**
 * The app's side of one page: it binds the host's service, gives it the display and the window token of a surface view, the size, and the page's content through a pipe, shows the surface the
 * host sends back, and passes on the relay's words, its words about the drawn page, and the end of the page. The host takes nothing else from the app and the app takes nothing back from the page but the relay's words. A host
 * that dies ends the page; it is not started again here. The session's state is the main thread's, where the connection's callbacks come too; [PageBinds] makes the bind and the release away from it.
 */
@RequiresApi(Build.VERSION_CODES.R)
internal class PageSession(
    private val context: Context,
    private val onWord: (PageWord) -> Unit,
    private val onEnded: (PageUnavailable?) -> Unit,
    private val onNews: (PageNews) -> Unit = {},
) {
    private val ownUid = Process.myUid()
    private var surface: SurfaceView? = null
    private var connection: ServiceConnection? = null
    private var host: Messenger? = null
    private var isFinished = false
    private val replies = Messenger(object : Handler(Looper.getMainLooper()) {
        override fun handleMessage(message: Message) = receive(message)
    })

    /** Asks for the host and returns; the page is started when the host is connected. The surface view must be in a window and have its size. */
    fun open(target: SurfaceView, content: PageContent) {
        @Suppress("DEPRECATION") val token = target.hostToken
        val display = target.display
        if (token == null || display == null || target.width <= 0 || target.height <= 0) return end(PageUnavailable.NO_SURFACE)
        surface = target
        val link = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName, binder: IBinder) = start(Messenger(binder), display.displayId, token, target.width, target.height, content)
            override fun onServiceDisconnected(name: ComponentName) = end(null)
            override fun onBindingDied(name: ComponentName) = end(null)
            override fun onNullBinding(name: ComponentName) = end(PageUnavailable.NO_SURFACE)
        }
        connection = link
        PageBinds.bind(context, Intent(context, PageHostService::class.java), link) { end(PageUnavailable.NO_SURFACE) }
    }

    /** Ends the page without a word to the screen. */
    fun close() {
        if (!isFinished) release()
    }

    private fun start(messenger: Messenger, displayId: Int, token: IBinder, width: Int, height: Int, content: PageContent) {
        if (isFinished) return
        host = messenger
        val pipe = ParcelFileDescriptor.createPipe()
        val data = Bundle().apply {
            putInt(PageMessages.DISPLAY, displayId)
            putBinder(PageMessages.TOKEN, token)
            putInt(PageMessages.WIDTH, width)
            putInt(PageMessages.HEIGHT, height)
            putParcelable(PageMessages.CONTENT, pipe[0])
        }
        try {
            messenger.send(Message.obtain(null, PageMessages.START).also { it.replyTo = replies; it.data = data })
        } catch (_: RemoteException) {
            pipe[0].close()
            pipe[1].close()
            return end(null)
        }
        pipe[0].close()
        Thread { writeThrough(pipe[1], content) }.start()
    }

    private fun writeThrough(write: ParcelFileDescriptor, content: PageContent) {
        try {
            ParcelFileDescriptor.AutoCloseOutputStream(write).use { writeContent(content, it) }
        } catch (_: IOException) {
            // The host went away or stopped reading: its end is what the app hears.
        }
    }

    private fun receive(message: Message) {
        if (isFinished || !isFromThisApp(message.sendingUid, ownUid)) return
        when (message.what) {
            PageMessages.SURFACE -> showSurface(message.data)
            PageMessages.WORD -> PageWord.entries.getOrNull(message.arg1)?.let(onWord)
            PageMessages.NEWS -> readNewsMessage(message.arg1, message.data)?.let(onNews)
            PageMessages.ENDED -> {
                // It has stopped by itself. A stop names no page, so one sent now could reach the page that has started there since.
                host = null
                end(readReason(message.data?.getString(PageMessages.REASON)))
            }
            else -> Unit
        }
    }

    private fun showSurface(data: Bundle?) {
        data?.classLoader = SurfaceControlViewHost.SurfacePackage::class.java.classLoader
        val shown = try {
            @Suppress("DEPRECATION") data?.getParcelable<SurfaceControlViewHost.SurfacePackage>(PageMessages.PACKAGE)
        } catch (_: RuntimeException) {
            null
        } ?: return end(PageUnavailable.NO_SURFACE)
        surface?.setChildSurfacePackage(shown)
    }

    private fun end(reason: PageUnavailable?) {
        if (isFinished) return
        release()
        onEnded(reason)
    }

    /**
     * However the page ends, its host is told before the bind is let go: the next page may be bound before this bind is released, and the host starts it only when this one is over. Both words
     * go from the main thread through the service's one binder, so the stop comes before that start.
     */
    private fun release() {
        isFinished = true
        try {
            host?.send(Message.obtain(null, PageMessages.STOP))
        } catch (_: RemoteException) {
            // The host is already gone.
        }
        connection?.let { PageBinds.unbind(context, it) }
        connection = null
        surface = null
        host = null
    }
}
