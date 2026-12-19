package agency.android.inbox.item.explanation.page

import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction
import java.security.MessageDigest
import java.util.Base64
import java.util.concurrent.ExecutorService
import java.util.concurrent.TimeUnit

// The libraries of a page, from the owner's home node: the page's frame asks no one, and neither does this device ask a public host. A library the node cannot give, that is too large, that does not match
// the integrity the page wrote, or that could not be put in a page whole is "not available": the page is drawn without it.

/** The most bytes of one library, and of all of a page's together. */
internal const val MOST_LIBRARY_BYTES = 4 * 1024 * 1024
internal const val MOST_LIBRARIES_BYTES = 8 * 1024 * 1024

/** Where the bytes of a library come from: the home node. Null when the node does not give it (not on its list, not found, too large, no answer). */
internal fun interface LibrarySource {
    fun bytesOf(url: String): ByteArray?
}

/** What would end an inline `script` or `style` early, or hide its end from the parser: such a file cannot be put in a page whole. */
private val UNSAFE_INLINE = Regex("</(script|style)|<!--", RegexOption.IGNORE_CASE)

private val ALGORITHMS = mapOf("sha256" to "SHA-256", "sha384" to "SHA-384", "sha512" to "SHA-512")

/** Whether the bytes match one of the hashes of an `integrity` value; a value with no hash this app knows checks nothing, as a browser does for a link. */
internal fun matchesIntegrity(bytes: ByteArray, integrity: String?): Boolean {
    val hashes = integrity?.split(SPACES).orEmpty().mapNotNull { token ->
        val dash = token.indexOf('-')
        val algorithm = ALGORITHMS[token.substring(0, maxOf(dash, 0)).lowercase()] ?: return@mapNotNull null
        algorithm to token.substring(dash + 1).substringBefore('?')
    }
    if (hashes.isEmpty()) return true
    return hashes.any { (algorithm, value) -> Base64.getEncoder().encodeToString(MessageDigest.getInstance(algorithm).digest(bytes)) == value }
}

private fun textOf(bytes: ByteArray, ref: LibraryRef): String? {
    if (bytes.isEmpty() || bytes.size > MOST_LIBRARY_BYTES || !matchesIntegrity(bytes, ref.integrity)) return null
    val text = try {
        Charsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(bytes)).toString()
    } catch (_: CharacterCodingException) {
        return null
    }
    // The web's decoder drops one leading byte order mark; the same bytes give the same text here, and the total counts that text.
    return text.removePrefix("\uFEFF").takeUnless(UNSAFE_INLINE::containsMatchIn)
}

private fun oneOf(ref: LibraryRef, source: LibrarySource): PageLibrary? {
    if (ref.address.kind == LibraryKind.FONT) return null
    val bytes = try { source.bytesOf(ref.address.url) } catch (interrupted: InterruptedException) { throw interrupted } catch (_: Exception) { return null }
    return bytes?.let { textOf(it, ref) }?.let { PageLibrary(ref.address.url, ref.address.kind.word, it) }
}

/**
 * The libraries that could be had, in the order the page named them, up to the page's total: one that would pass it is "not available" too, and so is each after it, which is never asked for.
 */
internal fun loadLibraries(refs: List<LibraryRef>, source: LibrarySource): List<PageLibrary> = LibraryTally().also { tally -> readInto(tally, refs, source) }.closeWithLibraries()

/** Reads the libraries in order into [tally] until it closes: when the time is up, or when one passes the page's total and nothing after it can be taken. */
private fun readInto(tally: LibraryTally, refs: List<LibraryRef>, source: LibrarySource) {
    for (ref in refs) {
        if (!tally.isOpen) return
        oneOf(ref, source)?.let(tally::add)
    }
}

/** The time all of a page's libraries together may take; the node answers them one after another and a node that answers slowly must not hold the page. */
internal const val LIBRARIES_WAIT_MS = 8_000L

/**
 * The libraries had so far, in the order they were named, kept by one reader and read by one waiter. [closeWithLibraries] gives what was in the tally when the time was up, as a list of its own,
 * and tells the reader to stop: a library that arrives later is added to nothing the page is drawn from.
 */
private class LibraryTally {
    private val had = ArrayList<PageLibrary>()
    private var total = 0L
    private var isClosed = false

    /** Takes the library in, unless it would pass the page's total; each library after one that passed the total passes it too, so the tally takes no more. */
    @Synchronized
    fun add(library: PageLibrary) {
        total += library.text.toByteArray(Charsets.UTF_8).size
        if (total <= MOST_LIBRARIES_BYTES) had += library
    }

    private val isPastTotal: Boolean get() = total > MOST_LIBRARIES_BYTES

    @Synchronized
    fun closeWithLibraries(): List<PageLibrary> {
        isClosed = true
        return had.toList()
    }

    @get:Synchronized
    val isOpen: Boolean get() = !isClosed && !isPastTotal
}

/**
 * [loadLibraries] with one deadline for all of them: the reading runs on [executor] and is waited for up to [waitMs]; the libraries not had by then are "not available" and the reading is
 * interrupted. A library that arrives after the deadline is never used, even when its bytes are fine and the reader does not stop at once.
 */
internal fun loadLibrariesWithin(refs: List<LibraryRef>, source: LibrarySource, executor: ExecutorService, waitMs: Long = LIBRARIES_WAIT_MS): List<PageLibrary> {
    if (refs.isEmpty()) return emptyList()
    val tally = LibraryTally()
    val reading = executor.submit { readInto(tally, refs, source) }
    try {
        reading.get(waitMs, TimeUnit.MILLISECONDS)
    } catch (_: java.util.concurrent.TimeoutException) {
        // The time is up: what is in the tally now is what the page gets.
    } catch (_: java.util.concurrent.ExecutionException) {
        // A reading that failed leaves the tally as it was.
    } finally {
        reading.cancel(true)
    }
    return tally.closeWithLibraries()
}
