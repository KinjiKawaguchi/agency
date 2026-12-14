package agency.android.inbox.item.explanation.page

import android.net.Uri

/** The words the relay says to its host, a closed set. The probe's word is not one: a host in a process of its own is never probed. */
internal enum class PageWord(val text: String) {
    READY("agency-page-ready"),
    DRAWN("agency-page-drawn"),
    BEAT("agency-page-beat"),
    MOVED("agency-page-moved"),
}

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

/** A message counts only from the relay's own document: the main frame, at exactly the origin the relay is served from. */
internal fun isFromRelay(sourceOrigin: Uri, isMainFrame: Boolean, relayOrigin: String): Boolean =
    isMainFrame && sourceOrigin.toString().trimEnd('/') == relayOrigin
