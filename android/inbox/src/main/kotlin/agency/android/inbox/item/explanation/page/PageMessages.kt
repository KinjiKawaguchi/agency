package agency.android.inbox.item.explanation.page

import android.os.Bundle
import android.os.IBinder
import android.os.ParcelFileDescriptor

/**
 * The messages between the app and the host's process, a closed set: the app asks to start a page or to stop it, and the host says where the page is drawn, what the relay said (a word, or a
 * word about the drawn page with what it is about), and that it ended.
 */
internal object PageMessages {
    const val START = 1
    const val STOP = 2
    const val SURFACE = 10
    const val WORD = 11
    const val ENDED = 12
    const val NEWS = 13

    const val DISPLAY = "display"
    const val TOKEN = "token"
    const val WIDTH = "width"
    const val HEIGHT = "height"
    const val CONTENT = "content"
    const val PACKAGE = "package"
    const val REASON = "reason"
    const val ABOUT = "about"

    /** The largest edge, in pixels, of the surface a page is drawn on. */
    const val MOST_EDGE = 8192
}

/** What the app asks the host to do: the display and window token the page is drawn into, its size, and the read end of the pipe the page's content comes through. */
internal class PageStart(val displayId: Int, val hostToken: IBinder, val width: Int, val height: Int, val content: ParcelFileDescriptor)

/** Reads a start message; null for anything missing or out of range, and the pipe is closed then. */
internal fun parseStart(data: Bundle?): PageStart? {
    if (data == null) return null
    data.classLoader = PageStart::class.java.classLoader
    val content = try {
        @Suppress("DEPRECATION") data.getParcelable<ParcelFileDescriptor>(PageMessages.CONTENT)
    } catch (_: RuntimeException) {
        null
    } ?: return null
    val parsed = try {
        val token = data.getBinder(PageMessages.TOKEN)
        val width = data.getInt(PageMessages.WIDTH)
        val height = data.getInt(PageMessages.HEIGHT)
        val isSized = width in 1..PageMessages.MOST_EDGE && height in 1..PageMessages.MOST_EDGE
        if (token == null || !isSized || !data.containsKey(PageMessages.DISPLAY)) null
        else PageStart(data.getInt(PageMessages.DISPLAY), token, width, height, content)
    } catch (_: RuntimeException) {
        null
    }
    if (parsed == null) content.close()
    return parsed
}

/** A word about the page as it travels: which word by its number, and what it is about, at most [MOST_NEWS_CHARACTERS] long; null for anything else. */
internal fun readNewsMessage(word: Int, data: Bundle?): PageNews? {
    val kind = PageNewsWord.entries.getOrNull(word) ?: return null
    val about = try {
        data?.getString(PageMessages.ABOUT)
    } catch (_: RuntimeException) {
        null
    } ?: return null
    return if (about.length + kind.text.length > MOST_NEWS_CHARACTERS) null else PageNews(kind, about)
}

/** A message counts only when this app sent it: the host's service is not exported, and the uid of a message that came through a messenger is the sender's. */
internal fun isFromThisApp(sendingUid: Int, ownUid: Int): Boolean = sendingUid == ownUid

/** The reason the host gives for ending a page, as it travels: the name of a [PageUnavailable], or none when the page ended by itself. */
internal fun readReason(name: String?): PageUnavailable? =
    if (name == null) null else PageUnavailable.entries.firstOrNull { it.name == name } ?: PageUnavailable.BAD_REQUEST
