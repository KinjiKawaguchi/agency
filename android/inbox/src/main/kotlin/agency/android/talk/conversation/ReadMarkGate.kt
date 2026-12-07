package agency.android.talk.conversation

import agency.android.client.talk.ConversationKey

/** Memory-only, shared by the readers opened in one talk session. UI dispatcher only. */
class ReadMarkGate {
    private data class Entry(val attempts: Int, val confirmed: Boolean = false)
    private var entries = emptyMap<Pair<ConversationKey, String>, Entry>()
    private var refused = false

    internal fun start(key: ConversationKey, id: String): Boolean {
        val entry = entries[key to id]
        if (refused || entry?.confirmed == true || (entry?.attempts ?: 0) >= 2) return false
        entries = entries + ((key to id) to Entry((entry?.attempts ?: 0) + 1))
        return true
    }

    internal fun confirm(key: ConversationKey, id: String) {
        val entry = entries[key to id] ?: return
        entries = entries + ((key to id) to entry.copy(confirmed = true))
    }

    internal fun refuse() { refused = true }
}
