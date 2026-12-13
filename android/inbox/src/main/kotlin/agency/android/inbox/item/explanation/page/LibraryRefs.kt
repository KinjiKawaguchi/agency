package agency.android.inbox.item.explanation.page

import org.jsoup.Jsoup
import org.jsoup.nodes.Element

// The libraries a page names, found by parsing the page as it was received (nothing in it runs): a `script` with an address, and a `link` that is a stylesheet and nothing else, whose address is on the
// list. The relay (web/public/frame/page.js) applies the same two tests when it puts a library in, so what is asked for here is what it can use. An element in a `template` is not asked for, as the web does not.

/** A library a page named, with the integrity it wrote for it, which is checked against what the node gave. */
internal data class LibraryRef(val address: LibraryAddress, val integrity: String?)

/** The types of a script that is code; any other is taken out by the relay and names no library. */
private val CODE_TYPES = setOf("", "text/javascript", "application/javascript", "module")

private fun isInTemplate(element: Element): Boolean = element.parents().any { it.normalName() == "template" }

private fun refOf(element: Element): LibraryRef? {
    val isScript = element.normalName() == "script"
    if (isScript && element.hasAttr("type") && trimmedLikeScript(element.attr("type")).lowercase() !in CODE_TYPES) return null
    if (!isScript && element.attr("rel").lowercase().split(SPACES).filter(String::isNotEmpty).joinToString(" ") != "stylesheet") return null
    val address = libraryAddressOf(element.attr(if (isScript) "src" else "href")) ?: return null
    if (address.kind != (if (isScript) LibraryKind.SCRIPT else LibraryKind.STYLE)) return null
    return LibraryRef(address, trimmedLikeScript(element.attr("integrity")).ifEmpty { null })
}

/** The libraries of the list that a page names, each once and the first [MOST_LIBRARIES] of them, in the order the page names them. */
internal fun libraryRefsOf(html: String): List<LibraryRef> =
    Jsoup.parse(html).select("script[src],link[href]")
        .filterNot(::isInTemplate)
        .mapNotNull(::refOf)
        .distinctBy { it.address.url }
        .take(MOST_LIBRARIES)
