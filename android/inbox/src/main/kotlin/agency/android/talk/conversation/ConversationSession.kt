package agency.android.talk.conversation

import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Reading
import agency.android.client.talk.*
import agency.android.talk.TalkAccess
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class ConversationProblem { READ, NOT_FOUND }

/** The conversation as the node answered it: not yet, failed, or whole. */
typealias ConversationRead = Reading<Conversation, Nothing>

/**
 * [read] is what the node answered; [asking] says a read is on its way, with the earlier answer kept meanwhile, and
 * [problem] why the last read failed, with the earlier answer kept when there is one.
 */
data class ConversationState(
    val access: TalkAccess = TalkAccess.AVAILABLE,
    val read: ConversationRead = Reading.Loading,
    val asking: Boolean = false,
    val problem: ConversationProblem? = null,
    val unread: Long? = null,
) {
    /** The conversation, once the node answered it whole: never a stand-in while it is read or after it failed. */
    val conversation: Conversation? get() = (read as? Reading.Complete)?.value
}

/** One selected conversation; visibility, not fetching, permits a read mark. UI dispatcher only. */
class ConversationSession internal constructor(
    private val key: ConversationKey,
    initial: ConversationState,
    private val canMark: Boolean,
    private val scope: CoroutineScope,
    private val read: suspend () -> Conversation,
    private val mark: suspend (String) -> ReadMarked,
    private val onUnread: (Long) -> Unit,
    private val onDenied: () -> Unit,
    private val marks: ReadMarkGate = ReadMarkGate(),
) : AutoCloseable {
    internal constructor(client: Conversations, key: ConversationKey, scope: CoroutineScope,
        onUnread: (Long) -> Unit, onDenied: () -> Unit, marks: ReadMarkGate = ReadMarkGate(),
        reads: kotlin.coroutines.CoroutineContext = Dispatchers.IO,
    ) : this(key, ConversationState(access = when {
        client.isGuest -> TalkAccess.HIDDEN
        !client.available -> TalkAccess.UNAVAILABLE
        else -> TalkAccess.AVAILABLE
    }), client.canMarkRead, scope,
        { withContext(reads) { client.conversation(key) } },
        { id -> withContext(reads) { client.markRead(key, id) } }, onUnread, onDenied, marks)

    private val mutable = MutableStateFlow(initial)
    val state = mutable.asStateFlow()
    private var readJob: Job? = null
    private var markJob: Job? = null
    private var readTurn = 0L
    private var life = 0L
    private var visibleIds = emptySet<String>()
    private var desired: String? = null
    private var attempted: String? = null
    private var acknowledged: String? = null

    init { refresh() }

    fun refresh() {
        if (state.value.access != TalkAccess.AVAILABLE) return
        val turn = ++readTurn
        readJob?.cancel()
        attempted = acknowledged
        mutable.value = state.value.copy(asking = true, problem = null)
        readJob = scope.launch {
            try {
                val answer = read()
                if (turn != readTurn) return@launch
                require(answer.key == key)
                mutable.value = state.value.copy(read = Reading.Complete(answer), asking = false)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) { if (turn == readTurn) failed(error) }
        }
    }

    fun visible(ids: Set<String>) {
        visibleIds = ids.toSet()
        if (!canMark || state.value.access != TalkAccess.AVAILABLE || state.value.asking) return
        val answer = state.value.conversation?.takeIf { it.readAt != null } ?: return
        val entries = answer.entries
        val candidate = entries.lastOrNull { it.id in ids && it.kind in setOf("message", "reply", "held") } ?: return
        val previous = entries.indexOfFirst { it.id == desired }
        if (entries.indexOf(candidate) < previous) return
        desired = candidate.id
        sendMark()
    }

    private fun sendMark() {
        val id = desired ?: return
        if (id !in visibleIds || id == attempted || markJob?.isActive == true) return
        if (state.value.conversation?.entries?.none { it.id == id } != false) return
        if (!marks.start(key, id)) return
        attempted = id
        val turn = life
        markJob = scope.launch {
            try {
                val answer = mark(id)
                if (turn != life) return@launch
                acknowledged = id
                attempted = id
                marks.confirm(key, id)
                mutable.value = state.value.copy(unread = answer.unread)
                onUnread(answer.unread)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) { if (turn == life) failed(error, marking = true) }
            finally {
                if (turn == life) {
                    markJob = null
                    if (desired != id) sendMark()
                }
            }
        }
    }

    private fun failed(error: Exception, marking: Boolean = false) {
        if (error is ConversationHttpFailure && error.status == 403) {
            if (marking) marks.refuse() else { close(); onDenied() }
            return
        }
        if (marking) return
        val missing = error is ConversationHttpFailure && error.status == 404
        if (missing) { desired = null; markJob?.cancel(); markJob = null; life++ }
        val problem = if (missing) ConversationProblem.NOT_FOUND else ConversationProblem.READ
        // A conversation the node no longer has, or none read yet, is unreadable, by the problem's name only.
        val kept = state.value.read.takeIf { !missing && it is Reading.Complete }
        mutable.value = state.value.copy(asking = false, problem = problem,
            read = kept ?: Reading.Unreadable(listOf(ReadFailure(problem.name))))
    }

    override fun close() {
        readTurn++; life++
        readJob?.cancel(); markJob?.cancel()
        desired = null; visibleIds = emptySet()
        mutable.value = ConversationState(access = TalkAccess.HIDDEN)
    }
}
