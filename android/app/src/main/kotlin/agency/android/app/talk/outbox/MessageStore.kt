package agency.android.app.talk.outbox

import agency.android.app.enrollment.KeyScope
import java.io.File
import java.io.FileOutputStream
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
    fun removeHome(origin: String)
}

@Suppress("UNUSED_PARAMETER")
internal class FileMessageStore(directory: File, syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
    syncDirectory: (File) -> Unit = {}) : MessageStore {
    override fun read(scope: KeyScope): MessageSnapshot = throw MessageStoreUnavailable()
    override fun write(previous: MessageSnapshot, entries: List<KeptMessage>): MessageSnapshot? = throw MessageStoreUnavailable()
    override fun removeHome(origin: String): Unit = throw MessageStoreUnavailable()
}
