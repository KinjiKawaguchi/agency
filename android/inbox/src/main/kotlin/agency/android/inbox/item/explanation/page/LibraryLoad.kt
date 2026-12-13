package agency.android.inbox.item.explanation.page

import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction
import java.security.MessageDigest
import java.util.Base64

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

/** The libraries that could be had, in the order the page named them, up to the page's total: one that would pass it is "not available" too, and so is each after it. */
internal fun loadLibraries(refs: List<LibraryRef>, source: LibrarySource): List<PageLibrary> {
    var total = 0L
    return refs.mapNotNull { ref -> oneOf(ref, source) }.filter { library ->
        total += library.text.toByteArray(Charsets.UTF_8).size
        total <= MOST_LIBRARIES_BYTES
    }
}
