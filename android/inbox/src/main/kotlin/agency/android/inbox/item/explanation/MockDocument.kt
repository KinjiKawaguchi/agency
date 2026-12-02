package agency.android.inbox.item.explanation

import org.jsoup.Jsoup
import org.jsoup.nodes.DocumentType
import java.util.Locale

private const val POLICY = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'"

/** Parse without a renderer or fetcher; removing navigation also prevents speculative DNS lookups. */
internal fun mockDocument(html: String): String {
    val document = Jsoup.parse(html)
    document.select("meta[http-equiv], link, base, iframe, frame, object, embed, form, script").remove()
    document.allElements.forEach { element ->
        val keys = element.attributes().asList().map { it.key }
        keys.filter { key ->
            val name = key.lowercase(Locale.ROOT)
            name == "href" || name.endsWith(":href") || name in setOf("action", "formaction", "ping")
        }.forEach(element::removeAttr)
    }
    document.outputSettings().prettyPrint(false)
    document.childNodes().filterIsInstance<DocumentType>().forEach { it.remove() }
    val head = document.head()
    head.prependElement("meta").attr("name", "viewport").attr("content", "width=device-width, initial-scale=1")
    head.prependElement("meta").attr("http-equiv", "x-dns-prefetch-control").attr("content", "off")
    head.prependElement("meta").attr("http-equiv", "Content-Security-Policy").attr("content", POLICY)
    return "<!doctype html>" + document.outerHtml()
}
