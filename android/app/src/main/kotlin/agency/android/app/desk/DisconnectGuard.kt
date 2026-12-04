package agency.android.app.desk

import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

/** Null ids mean unreadable, not zero. Compare identities as well as the displayed count. */
internal data class DisconnectSnapshot(val ids: Set<String>?,
    val messageIds: Set<String>? = emptySet(), val draftIds: Set<String>? = emptySet(),
    val revision: String? = null,
) {
    val count: Int? get() = ids?.size
}
internal sealed interface DisconnectPrompt {
    data object Checking : DisconnectPrompt
    data class Confirm(val snapshot: DisconnectSnapshot) : DisconnectPrompt
}

/** The inspector calls back while holding the delivery gate, so confirmation and invalidation are atomic. */
internal class DisconnectGuard(
    private val jobs: CoroutineScope,
    private val inspect: suspend ((DisconnectSnapshot) -> Unit) -> Unit,
    private val leave: (String?) -> Unit,
) {
    private val current = MutableStateFlow<DisconnectPrompt?>(null)
    val state: StateFlow<DisconnectPrompt?> = current.asStateFlow()
    private var work: Job? = null
    private var destination: String? = null

    fun request(next: String? = null) {
        if (current.value != null) return
        destination = next
        check(null)
    }

    fun confirm() {
        val previous = (current.value as? DisconnectPrompt.Confirm)?.snapshot ?: return
        check(previous)
    }

    fun cancel() {
        work?.cancel()
        work = null
        current.value = null
        destination = null
    }

    private fun check(previous: DisconnectSnapshot?) {
        current.value = DisconnectPrompt.Checking
        work = jobs.launch {
            inspect { fresh ->
                if (fresh.count == 0 || (previous != null && fresh == previous)) leave(destination)
                else current.value = DisconnectPrompt.Confirm(fresh)
            }
        }
    }
}
