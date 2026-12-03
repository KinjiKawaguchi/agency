package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.client.talk.ConversationKey

internal data class DraftScope(val owner: KeyScope, val conversation: ConversationKey) {
    init {
        require(listOf(conversation.org, conversation.team).all { it.matches(Regex("[a-z0-9][a-z0-9-]{0,39}")) })
        require(conversation.talkWith.matches(Regex("[A-Za-z0-9][A-Za-z0-9_-]{0,119}")))
    }
}

/** A read ticket, scoped to both a home generation and a conversation revision. Never log its text. */
internal class DraftSnapshot internal constructor(val scope: DraftScope, val text: String,
    internal val generation: String, internal val revision: String?) {
    override fun toString(): String = "DraftSnapshot"
}

internal open class DraftUnavailable : Exception("The message draft is unavailable")

/** Permission to replace only an unreadable value in this conversation and home generation. */
internal class DraftReplacement internal constructor(val scope: DraftScope, internal val generation: String) {
    override fun toString(): String = "DraftReplacement"
}
internal class DraftUnreadable(val replacement: DraftReplacement) : DraftUnavailable()

internal interface MessageDraftStore {
    fun replaceUnreadable(previous: DraftReplacement, text: String): DraftSnapshot?

    fun read(scope: DraftScope): DraftSnapshot
    /** Null means another edit or a home retirement superseded this ticket. It is never an overwrite. */
    fun write(previous: DraftSnapshot, text: String): DraftSnapshot?
    fun removeHome(origin: String)
}

internal class FileMessageDraftStore(private val directory: java.io.File,
    private val syncFile: (java.io.FileOutputStream) -> Unit = { it.fd.sync() },
    private val syncDirectory: (java.io.File) -> Unit) : MessageDraftStore {
    override fun read(scope: DraftScope): DraftSnapshot = throw DraftUnavailable()
    override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? = throw DraftUnavailable()
    override fun replaceUnreadable(previous: DraftReplacement, text: String): DraftSnapshot? = throw DraftUnavailable()
    override fun removeHome(origin: String): Unit = throw DraftUnavailable()
}
