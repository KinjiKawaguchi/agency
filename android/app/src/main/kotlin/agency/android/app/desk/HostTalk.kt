package agency.android.app.desk

import agency.android.client.talk.*
import agency.android.client.reading.Reading
import agency.android.talk.conversation.ReadMarkGate
import agency.android.app.enrollment.AccountChanged
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

internal data class HostTalkState(
    val visible: Boolean = false, val read: Reading<ConversationClient, Nothing> = Reading.Unreadable(emptyList()),
    val client: ConversationClient? = null, val selected: ConversationKey? = null,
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

    fun open(read: suspend () -> ConversationClient) {
        if (state.value.denied || state.value.read is Reading.Loading) return
        val turn = ++generation
        job?.cancel()
        mutable.value = HostTalkState(visible = true, read = Reading.Loading)
        job = scope.launch {
            try {
                val client = withContext(io) { read() }
                if (turn != generation) return@launch
                if (client.isGuest) deny()
                else mutable.value = HostTalkState(visible = true, client = client, read = Reading.Complete(client))
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) {
                if (turn != generation) return@launch
                if (error is AccountChanged) { reset(); accountChanged() }
                else mutable.value = HostTalkState(visible = true, read = Reading.Unreadable(emptyList()), problem = hostProblem(error))
            }
        }
    }

    fun refresh() { mutable.value = state.value.copy(refresh = state.value.refresh + 1) }

    fun select(key: ConversationKey?) {
        if (state.value.client != null && !state.value.denied) mutable.value = state.value.copy(selected = key)
    }

    fun deny() { reset(); mutable.value = HostTalkState(denied = true) }
    fun hide() { val denied = state.value.denied; reset(); mutable.value = HostTalkState(denied = denied) }
    fun reset() {
        generation++; job?.cancel(); job = null
        mutable.value = HostTalkState()
    }
}
