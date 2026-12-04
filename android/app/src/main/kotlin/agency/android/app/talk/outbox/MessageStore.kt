package agency.android.app.talk.outbox

import agency.android.app.talk.storage.HomeContents

import agency.android.app.enrollment.KeyScope
import kotlinx.serialization.Serializable

@Serializable
internal data class KeptMessage(val publicKey: String, val document: String, val agentLabel: String,
    val phase: MessagePhase = MessagePhase.QUEUED, val attempts: Int = 0,
    val nextAtEpochMillis: Long? = null, val status: Int? = null) {
    override fun toString(): String = "KeptMessage"
}

@Serializable internal enum class MessagePhase { QUEUED, SIGN_IN, STOPPED, REFUSED, UNEXPECTED }

/** A compare-and-set ticket, including an empty queue's durable revision. */
internal class MessageSnapshot internal constructor(val scope: KeyScope, entries: List<KeptMessage>,
    internal val generation: String, internal val revision: String) {
    val entries: List<KeptMessage> = entries.toList()
    override fun toString(): String = "MessageSnapshot"
}

internal class MessageStoreUnavailable : Exception("Kept messages are not available.")

internal interface MessageStore {
    fun read(scope: KeyScope): MessageSnapshot
    /** Null means a newer write or disconnect invalidated the ticket; never retry with a fresh ticket blindly. */
    fun write(previous: MessageSnapshot, entries: List<KeptMessage>): MessageSnapshot?
    /** Inspect every account at this home; an unreadable record throws, never returns empty. */
    fun inspectHome(origin: String): HomeContents
    fun removeHome(origin: String)
}
