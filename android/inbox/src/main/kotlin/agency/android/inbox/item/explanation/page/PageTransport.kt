package agency.android.inbox.item.explanation.page

import agency.android.client.inbox.explanation.PAGE_FALLBACK_LIMIT
import agency.android.client.inbox.explanation.PAGE_HTML_LIMIT
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/** The protocol's limits on a page: its text and its fallback in characters (the client's, read with the explanation), and at most 8 libraries of 8 MiB together. */
internal const val MOST_PAGE_CHARACTERS = PAGE_HTML_LIMIT
internal const val MOST_FALLBACK_CHARACTERS = PAGE_FALLBACK_LIMIT
internal const val MOST_LIBRARIES = 8

/** The most bytes one page's content takes on the way to the host: the libraries' 8 MiB, the page and the fallback in their longest form, and the length of each text. */
internal const val MOST_CONTENT_BYTES = 8 * 1024 * 1024 + 1024 * 1024

/** Writes a page's content as length-prefixed texts: the page, the fallback, the number of libraries, and each library's address, kind and text. A binder carries a little under 1 MiB, so a page goes through a pipe. */
internal fun writeContent(content: PageContent, output: OutputStream) {
    val data = DataOutputStream(output.buffered())
    writeText(data, content.html)
    writeText(data, content.fallback)
    data.writeInt(content.libraries.size)
    content.libraries.forEach { library ->
        writeText(data, library.url)
        writeText(data, library.kind)
        writeText(data, library.text)
    }
    data.flush()
}

private fun writeText(data: DataOutputStream, text: String) {
    val bytes = text.toByteArray(Charsets.UTF_8)
    data.writeInt(bytes.size)
    data.write(bytes)
}

/**
 * Reads what [writeContent] wrote, within the protocol's limits: null for anything else (a length beyond what is left of the budget, a page that is empty or too long, more libraries than the
 * protocol allows, a stream that ends early or goes on after the last text). Nothing is allocated for a length before it is checked against the budget.
 */
internal fun readContent(input: InputStream): PageContent? = try {
    readWithin(DataInputStream(input), Budget(MOST_CONTENT_BYTES))
} catch (_: IOException) {
    null
}

private class Budget(private var left: Int) {
    fun text(data: DataInputStream): String? {
        val length = data.readInt()
        if (length < 0 || length > left) return null
        left -= length
        val bytes = ByteArray(length)
        data.readFully(bytes)
        return String(bytes, Charsets.UTF_8)
    }
}

private fun readWithin(data: DataInputStream, budget: Budget): PageContent? {
    val html = budget.text(data) ?: return null
    val fallback = budget.text(data) ?: return null
    if (html.isEmpty() || html.length > MOST_PAGE_CHARACTERS || fallback.length > MOST_FALLBACK_CHARACTERS) return null
    val count = data.readInt()
    if (count !in 0..MOST_LIBRARIES) return null
    val libraries = ArrayList<PageLibrary>(count)
    repeat(count) {
        val url = budget.text(data) ?: return null
        val kind = budget.text(data) ?: return null
        val text = budget.text(data) ?: return null
        libraries += PageLibrary(url, kind, text)
    }
    return if (data.read() == -1) PageContent(html, fallback, libraries) else null
}
