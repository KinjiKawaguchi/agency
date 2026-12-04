package agency.android.app.desk

import agency.android.client.talk.*
import agency.android.talk.conversation.ReadMarkGate
import agency.android.app.enrollment.AccountChanged
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

internal data class HostTalkState(
    val visible: Boolean = false, val reading: Boolean = false,
    val client: Conversations? = null, val selected: ConversationKey? = null,
    val readMarks: ReadMarkGate = ReadMarkGate(),
    val problem: HostProblem? = null, val denied: Boolean = false, val refresh: Long = 0,
)

/** A talk session never survives leaving its admitted home/account. */
internal class HostTalk(private val scope: CoroutineScope, private val io: CoroutineDispatcher,
    private val accountChanged: () -> Unit = {},
) {
    private val mutable = MutableStateFlow(HostTalkState())
    val state = mutable.asStateFlow()
    private var job: Job? = null
    private var generation = 0L
    private var navigationListeners: Map<Any, () -> Unit> = emptyMap()

    fun onNavigation(callback: () -> Unit): () -> Unit {
        val token = Any()
        navigationListeners = navigationListeners + (token to callback)
        return { navigationListeners = navigationListeners - token }
    }
    private fun navigating() { navigationListeners.values.forEach { it() } }

    fun open(read: suspend () -> Conversations) {
        if (state.value.denied || state.value.reading) return
        navigating()
        val turn = ++generation
        job?.cancel()
        mutable.value = HostTalkState(visible = true, reading = true)
        job = scope.launch {
            try {
                val client = withContext(io) { read() }
                if (turn != generation) return@launch
                if (client.isGuest) deny()
                else mutable.value = HostTalkState(visible = true, client = client)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) {
                if (turn != generation) return@launch
                if (error is AccountChanged) { reset(); accountChanged() }
                else mutable.value = HostTalkState(visible = true, problem = hostProblem(error))
            }
        }
    }

    fun refresh() { mutable.value = state.value.copy(refresh = state.value.refresh + 1) }

    fun select(key: ConversationKey?) {
        navigating()
        if (state.value.client != null && !state.value.denied) mutable.value = state.value.copy(selected = key)
    }

    fun deny() { reset(); mutable.value = HostTalkState(denied = true) }
    fun hide() { val denied = state.value.denied; reset(); mutable.value = HostTalkState(denied = denied) }
    fun reset() {
        navigating()
        generation++; job?.cancel(); job = null
        mutable.value = HostTalkState()
    }
}
