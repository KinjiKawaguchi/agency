package agency.android.inbox.item.explanation.page

import android.app.Service
import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.Parcelable
import android.os.Process
import android.view.SurfaceControlViewHost
import android.view.View
import android.webkit.WebView
import androidx.annotation.RequiresApi
import androidx.core.content.ContextCompat
import java.util.concurrent.Executors

/**
 * The process that draws pages. It runs in a process of its own with a web view data directory of its own, is not exported and has no intent filter, and holds nothing of the app's: no token,
 * no key, no session and no file (the app's own state is built lazily in the app's process and nothing here asks for it). It sets the proxy that is not there once when it starts and never
 * clears it. One bind is one page: the endpoint of a bind draws its page and is finished, and the service ends with its last bind.
 */
internal class PageHostService : Service() {
    private var endpoint: PageEndpoint? = null
    private val background = Executors.newSingleThreadExecutor()

    override fun onBind(intent: Intent): IBinder {
        val main = Handler(Looper.getMainLooper())
        val point = PageEndpoint(Process.myUid(), environmentOf(main))
        endpoint?.stop()
        endpoint = point
        // The data directory is set before anything of the web view is loaded in this process, and the proxy override loads it.
        if (PageProcess.isPrepared) PageProxy.apply(ContextCompat.getMainExecutor(this)) { point.proxyApplied() }
        val handler = object : Handler(Looper.getMainLooper()) {
            override fun handleMessage(message: Message) = point.handle(message)
        }
        return Messenger(handler).binder
    }

    override fun onUnbind(intent: Intent): Boolean {
        endpoint?.stop()
        endpoint = null
        return false
    }

    override fun onDestroy() {
        endpoint?.stop()
        background.shutdown()
        super.onDestroy()
    }

    private fun environmentOf(main: Handler) = PageEnvironment(
        isProcessPrepared = { PageProcess.isPrepared },
        features = ::hostFeatures,
        isProxyApplied = { PageProxy.isApplied },
        newHost = { onWord, onEnded -> PageHost(this, onWord, onEnded) },
        newEmbedding = { displayId, token -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) ViewHostEmbedding(this, displayId, token) else null },
        readInBackground = { read, then -> background.execute { val page = read(); main.post { then(page) } } },
        later = { delay, action -> main.postDelayed(action, delay) },
    )

}

/**
 * What the process does once for all its pages: the web view's data directory is a suffix of its own, set before the first web view of the process exists and kept for the process's life
 * (the service is destroyed with each page's bind and the process is not, so a second call would find a web view already loaded). Where it cannot be set, no page is drawn.
 */
internal object PageProcess {
    private const val DATA_SUFFIX = "page"

    val isPrepared: Boolean by lazy {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.P && try {
            WebView.setDataDirectorySuffix(DATA_SUFFIX)
            true
        } catch (_: IllegalStateException) {
            false
        }
    }
}

/** The host's view shown in a window the app owns: the view is drawn by this process into a surface the app puts in its own window, and touches reach it and nothing else. */
@RequiresApi(Build.VERSION_CODES.R)
internal class ViewHostEmbedding(private val context: Context, displayId: Int, hostToken: IBinder) : Embedding {
    private val host: SurfaceControlViewHost? = context.getSystemService(DisplayManager::class.java).getDisplay(displayId)
        ?.let { SurfaceControlViewHost(context, it, hostToken) }

    override fun show(view: View, width: Int, height: Int): Parcelable? {
        val target = host ?: return null
        target.setView(view, width, height)
        return target.surfacePackage
    }

    override fun release() {
        host?.release()
    }
}
