package agency.android.inbox.item.explanation.page

import android.content.Context
import android.os.Build
import android.view.SurfaceView

/** Starts one page in a surface and gives back what ends it. The screen draws and the clock is the screen's; this is only how a page is started, so that the screen can be tried without a host process. */
internal fun interface PageLauncher {
    fun launch(target: SurfaceView, content: PageContent, onWord: (PageWord) -> Unit, onNews: (PageNews) -> Unit, onEnded: (PageUnavailable?) -> Unit): AutoCloseable
}

/** The launcher of the app: the page is drawn by the host process through a [PageSession]. Before the version of Android that has a surface that another process fills, no page is drawn. */
internal class SessionPageLauncher(private val context: Context) : PageLauncher {
    override fun launch(target: SurfaceView, content: PageContent, onWord: (PageWord) -> Unit, onNews: (PageNews) -> Unit, onEnded: (PageUnavailable?) -> Unit): AutoCloseable {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            onEnded(PageUnavailable.NO_SURFACE)
            return AutoCloseable {}
        }
        val session = PageSession(context, onWord, onEnded, onNews)
        session.open(target, content)
        return AutoCloseable(session::close)
    }
}
