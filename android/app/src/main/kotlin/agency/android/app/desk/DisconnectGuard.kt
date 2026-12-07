package agency.android.app.desk

import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

/** Null ids mean unreadable, not zero. Compare identities as well as the displayed count. */
internal data class DisconnectSnapshot(val ids: Set<String>?,
    val messageIds: Set<String>?, val draftIds: Set<String>?,
    val revision: String? = null,
) {
    val count: Int? get() = ids?.size
    val messageCount: Int? get() = messageIds?.size
    val losesDecisions: Boolean get() = ids?.isEmpty() != true
    val losesMessages: Boolean get() = messageIds?.isEmpty() != true
    val losesDrafts: Boolean get() = draftIds?.isEmpty() != true
    val verifiedEmpty: Boolean get() = !losesDecisions && !losesMessages && !losesDrafts
}
/** What leaving would discard: decisions not yet sent, messages not yet sent, and drafts. */
internal enum class DisconnectPart { DECISIONS, MESSAGES, DRAFTS }

/**
 * The check before leaving: [Reading.Loading] while it runs, then the snapshot, [Reading.Partial] naming each part that
 * could not be read. A part read is whole, so its count is true of it; a part missing is said to be unreadable, never none.
 */
internal typealias DisconnectRead = Reading<DisconnectSnapshot, DisconnectPart>

internal fun disconnectReading(snapshot: DisconnectSnapshot): DisconnectRead {
    val missing = listOfNotNull(
        DisconnectPart.DECISIONS.takeIf { snapshot.ids == null },
        DisconnectPart.MESSAGES.takeIf { snapshot.messageIds == null },
        DisconnectPart.DRAFTS.takeIf { snapshot.draftIds == null },
    ).map { Missing(it, MissingState.Unreadable) }
    return if (missing.isEmpty()) Reading.Complete(snapshot) else Reading.Partial(snapshot, missing)
}

/** The snapshot the check answered, whole or with parts it could not read; null while it runs. */
internal val DisconnectRead.snapshot: DisconnectSnapshot? get() = when (this) {
    is Reading.Complete -> value
    is Reading.Partial -> readSoFar
    else -> null
}

/** The inspector calls back while holding the delivery gate, so confirmation and invalidation are atomic. */
internal class DisconnectGuard(
    private val jobs: CoroutineScope,
    private val inspect: suspend ((DisconnectSnapshot) -> Unit) -> Unit,
    private val leave: (String?) -> Unit,
) {
    /** Null while no one asked to leave. */
    private val current = MutableStateFlow<DisconnectRead?>(null)
    val state: StateFlow<DisconnectRead?> = current.asStateFlow()
    private var work: Job? = null
    private var destination: String? = null
    private var inspection: Any? = null

    fun request(next: String? = null) {
        if (current.value != null) return
        destination = next
        check(null)
    }

    fun confirm() {
        val previous = current.value?.snapshot ?: return
        check(previous)
    }

    fun cancel() {
        inspection = null
        work?.cancel()
        work = null
        current.value = null
        destination = null
    }

    private fun check(previous: DisconnectSnapshot?) {
        val ticket = Any()
        inspection = ticket
        current.value = Reading.Loading
        work = jobs.launch {
            inspect { fresh ->
                if (inspection !== ticket) return@inspect
                inspection = null
                if (fresh.verifiedEmpty || (previous != null && fresh == previous)) leave(destination)
                else current.value = disconnectReading(fresh)
            }
        }
    }
}
