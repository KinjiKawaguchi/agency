package agency.android.inbox.item.explanation

import androidx.compose.runtime.compositionLocalOf

/** Where the libraries of a request's page are read from: the owner's home node and no one else. The bytes of the library at [url], or null when the node does not give it. */
fun interface PageLibraryReader {
    fun bytesOf(url: String): ByteArray?
}

/**
 * The reader of a page's libraries. The screen that holds the node provides it; where none is provided (a node that does not say `requestPages`, a guest, a preview) a page is drawn with no
 * library, and a library it names is "not available".
 */
val LocalPageLibraries = compositionLocalOf<PageLibraryReader?> { null }
