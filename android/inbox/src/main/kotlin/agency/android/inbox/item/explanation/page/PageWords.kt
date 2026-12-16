package agency.android.inbox.item.explanation.page

import android.net.Uri

/** The words the relay says to its host, a closed set. The probe's word is not one: a host in a process of its own is never probed. */
internal enum class PageWord(val text: String) {
    READY("agency-page-ready"),
    DRAWN("agency-page-drawn"),
    BEAT("agency-page-beat"),
    MOVED("agency-page-moved"),
}

/**
 * The words the relay says about the page once it is drawn, each followed by what it is about: its places, as JSON, and the option it recommends. The host passes these two on and no other:
 * the pick's words are not among them, since this host asks for no pick.
 */
internal enum class PageNewsWord(val text: String) {
    PLACES("agency-page-places "),
    RECOMMENDS("agency-page-recommends "),
}

/** One of the words about the page, with what it is about, as the relay said it: the app reads it again as untrusted text. */
internal data class PageNews(val word: PageNewsWord, val text: String)

/** The longest text of a word about the page that the host reads, the word itself included: fifty places with their longest ids and headings, each character escaped, fit. */
internal const val MOST_NEWS_CHARACTERS = 80_000

/** The name the listener has in the relay's document, and the one place its objects are injected: the relay's own origin and no other. */
internal const val LISTENER_NAME = "agencyPageHost"

/**
 * What the relay's adapter sends is the run's secret, a space and one word. A message that is anything else (another word, no secret, the secret of another run, more text, or none) is
 * no word. The page cannot make one: its frame never gets the listener's object, and the secret is held in the relay's own document.
 */
internal fun readWord(message: String, secret: String): PageWord? {
    if (secret.isEmpty() || !message.startsWith(secret)) return null
    val rest = message.substring(secret.length)
    if (rest.isEmpty() || rest[0] != ' ') return null
    val text = rest.substring(1)
    return PageWord.entries.firstOrNull { it.text == text }
}

/** A word about the page, sent as a word is (the run's secret, a space, then the word and what it is about); null for anything else, or for one longer than [MOST_NEWS_CHARACTERS]. */
internal fun readNews(message: String, secret: String): PageNews? {
    if (secret.isEmpty() || !message.startsWith("$secret ")) return null
    val said = message.substring(secret.length + 1)
    if (said.length > MOST_NEWS_CHARACTERS) return null
    val word = PageNewsWord.entries.firstOrNull { said.startsWith(it.text) } ?: return null
    return PageNews(word, said.substring(word.text.length))
}

/** A message counts only from the relay's own document: the main frame, at exactly the origin the relay is served from. */
internal fun isFromRelay(sourceOrigin: Uri, isMainFrame: Boolean, relayOrigin: String): Boolean =
    isMainFrame && sourceOrigin.toString().trimEnd('/') == relayOrigin
