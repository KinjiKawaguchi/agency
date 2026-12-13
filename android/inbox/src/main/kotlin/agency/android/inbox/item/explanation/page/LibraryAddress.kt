package agency.android.inbox.item.explanation.page

// The short list of public libraries a page may name (docs/protocol.md, "Request pages"). An address is on the list only when the whole string, byte for byte, has one of the forms below: the host, then
// the pinned version in the path, then a file of a kind the page may load. It is never parsed first (a parser would resolve `..`, lower-case the host, drop a port and so make a different address of the one
// that was written). The web client holds the same rule and so does the node, so that the app asks the node for nothing that is off the list.

internal enum class LibraryKind(val word: String) { SCRIPT("script"), STYLE("style"), FONT("font") }

/** An address on the list, as the page wrote it (without the white space around it), and what its file is. */
internal data class LibraryAddress(val url: String, val kind: LibraryKind)

/** The longest address taken at all: a bound on the work the forms do on a string a page chose. */
internal const val MOST_ADDRESS_CHARACTERS = 300

private val KINDS = mapOf("js" to LibraryKind.SCRIPT, "mjs" to LibraryKind.SCRIPT, "css" to LibraryKind.STYLE, "woff2" to LibraryKind.FONT)

private const val NAME = "(?:@[a-z0-9~-][a-z0-9._~-]*/)?[a-z0-9~-][a-z0-9._~-]*"
private const val VERSION = "\\d+\\.\\d+\\.\\d+(?:-[0-9A-Za-z-]+(?:\\.[0-9A-Za-z-]+)*)?"
private const val FILE = "(?:(?!\\./)[A-Za-z0-9._-]+/)*[A-Za-z0-9._-]+\\.(?:js|mjs|css|woff2)"
private const val LIBRARY = "(?!\\./)[A-Za-z0-9._-]+"

private val FORMS = listOf(
    Regex("https://cdn\\.jsdelivr\\.net/npm/$NAME@$VERSION/$FILE"),
    Regex("https://unpkg\\.com/$NAME@$VERSION/$FILE"),
    Regex("https://cdnjs\\.cloudflare\\.com/ajax/libs/$LIBRARY/$VERSION/$FILE"),
)

/** The white space and line terminators of the language the relay is written in: what its `trim` takes off the ends of a value and its `\s` splits on. */
private const val SCRIPT_SPACES = "\\t\\n\\u000B\\u000C\\r \\u00A0\\u1680\\u2000-\\u200A\\u2028\\u2029\\u202F\\u205F\\u3000\\uFEFF"
private val SPACE = Regex("[$SCRIPT_SPACES]")
internal val SPACES = Regex("[$SCRIPT_SPACES]+")

/** [text] without the script space at its ends. */
internal fun trimmedLikeScript(text: String): String = text.trim { SPACE.matches(it.toString()) }

/** The address and its kind when it is on the list, or null. White space around it is not part of it. */
internal fun libraryAddressOf(address: String): LibraryAddress? {
    val url = trimmedLikeScript(address)
    if (url.length > MOST_ADDRESS_CHARACTERS || ".." in url || FORMS.none { it.matches(url) }) return null
    val kind = KINDS[url.substringAfterLast('.')] ?: return null
    return LibraryAddress(url, kind)
}
