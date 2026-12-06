package agency.android.app.desk

import agency.android.client.talk.*
import agency.android.talk.conversation.ReadMarkGate
import agency.android.app.enrollment.AccountChanged
import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Reading
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

/** The conversations the talk entry opened: being opened, failed (its cause names the host's problem), or open. */
internal typealias TalkSessionRead = Reading<Conversations, Nothing>

/** `session` is null until the entry is opened, and again once it is hidden. */
internal data class HostTalkState(
    val visible: Boolean = false, val session: TalkSessionRead? = null,
    val selected: ConversationKey? = null, val readMarks: ReadMarkGate = ReadMarkGate(),
    val denied: Boolean = false, val refresh: Long = 0,
) {
    /** The conversations, once opened: never a stand-in while they are being opened or failed. */
    val client: Conversations? get() = (session as? Reading.Complete)?.value

    /** Why the conversations could not be opened. */
    val problem: HostProblem? get() =
        (session as? Reading.Unreadable)?.failures?.firstNotNullOfOrNull { (it.cause as? TalkOpenFailed)?.problem }
}

/** The cause a failed open keeps: the host's problem only, never the node's words or the exception it came from. */
private class TalkOpenFailed(val problem: HostProblem) : Exception(problem.name)

private fun unreadable(error: Exception): TalkSessionRead =
    Reading.Unreadable(listOf(ReadFailure("the conversations could not be opened", cause = TalkOpenFailed(hostProblem(error)))))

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

    /** Opens the conversations, on [select]'s conversation once they are open. */
    fun open(select: ConversationKey? = null, read: suspend () -> Conversations) {
        if (state.value.denied || state.value.session == Reading.Loading) return
        navigating()
        val turn = ++generation
        job?.cancel()
        mutable.value = HostTalkState(visible = true, session = Reading.Loading)
        job = scope.launch {
            try {
                val client = withContext(io) { read() }
                if (turn != generation) return@launch
                if (client.isGuest) deny()
                else mutable.value = HostTalkState(visible = true, session = Reading.Complete(client), selected = select)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) {
                if (turn != generation) return@launch
                if (error is AccountChanged) { reset(); accountChanged() }
                else mutable.value = HostTalkState(visible = true, session = unreadable(error))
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
