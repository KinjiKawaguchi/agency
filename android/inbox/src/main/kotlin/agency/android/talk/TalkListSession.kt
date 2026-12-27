package agency.android.talk

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Missing
import agency.android.client.reading.MissingState
import agency.android.client.reading.Reading
import agency.android.client.reading.map
import agency.android.client.talk.*
import agency.android.client.text.trimNodeWhitespace
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class TalkAccess { AVAILABLE, UNAVAILABLE, HIDDEN }
enum class TalkProblem { UNREACHABLE, REFUSED, OTHER }

/**
 * A list the node answered: whole, or [Reading.Partial] naming the teams it could not read, whose rows are not in it,
 * so that no count and no empty line is drawn of it.
 */
typealias TalkListRead = Reading<ConversationList, UnreadTeam>

/** The list the node answered, whole or partial by the teams it says it could not read. */
fun talkListReading(list: ConversationList): TalkListRead =
    if (list.unavailable.isEmpty()) Reading.Complete(list)
    else Reading.Partial(list, list.unavailable.map { Missing(it, MissingState.Unreadable) })

/** The rows answered so far, whole or not: rows are drawn from them, a count or an empty line only from [Reading.Complete]. */
val TalkListRead.rows: ConversationList? get() = when (this) {
    is Reading.Complete -> value
    is Reading.Partial -> readSoFar
    else -> null
}

/**
 * [base] is the list without a query, [answer] the answer to the query asked last. While [asking] names a query whose
 * answer is on its way, the earlier answer stays; [problem] is why the last ask failed, with the earlier answer kept.
 */
data class TalkListState(
    val access: TalkAccess = TalkAccess.AVAILABLE,
    val canSearch: Boolean = false,
    val canReadMarks: Boolean = false,
    val query: String = "",
    val base: TalkListRead = Reading.Loading,
    val answer: TalkListRead = Reading.Loading,
    val asking: String? = null,
    val problem: TalkProblem? = null,
    /** A read the person asked for is under way. */
    val isReadAsked: Boolean = false,
)

/** Owned by one admitted account. Call on the UI dispatcher; close before changing accounts. */
class TalkListSession internal constructor(
    initial: TalkListState,
    private val scope: CoroutineScope,
    private val read: suspend (String) -> ConversationList,
    private val debounceMillis: Long = 300,
) : AutoCloseable {
    /** `reads` is where the blocking reads run. */
    constructor(client: Conversations, scope: CoroutineScope, reads: kotlin.coroutines.CoroutineContext = Dispatchers.IO) : this(
        TalkListState(access = when {
            client.isGuest -> TalkAccess.HIDDEN
            !client.available -> TalkAccess.UNAVAILABLE
            else -> TalkAccess.AVAILABLE
        }, canSearch = client.canSearch, canReadMarks = client.canMarkRead),
        scope,
        { query -> withContext(reads) { if (query.isEmpty()) client.list() else client.search(query) } },
    )

    private val mutable = MutableStateFlow(initial)
    val state = mutable.asStateFlow()
    private var request: Job? = null
    private var generation = 0L

    init { refresh() }

    fun changeQuery(query: String) {
        if (!state.value.canSearch || state.value.base.rows == null || query == state.value.query) return
        if (query.codePointCount(0, query.length) > 100 || query.codePoints().anyMatch { it in 0xD800..0xDFFF }) return
        // Another query is another read: the one the person asked for is no longer what is waited for.
        mutable.value = state.value.copy(query = query, isReadAsked = false)
        load(debounce = true)
    }

    /** The node's read-mark answer, never a count inferred from visible entries. */
    fun marked(key: ConversationKey, unread: Long) {
        if (state.value.access != TalkAccess.AVAILABLE || !state.value.canReadMarks) return
        require(unread in 0..4_294_967_295L)
        fun ConversationList.updated() = copy(agents = agents.map { if (it.key == key) it.copy(unread = unread) else it })
        mutable.value = state.value.copy(base = state.value.base.map { it.updated() }, answer = state.value.answer.map { it.updated() })
    }

    fun refresh() = load(debounce = false)

    /** A read the person asked for, by pulling the list down or by the button of a failed read: one under way is not started again. */
    fun readAgain() {
        if (state.value.access != TalkAccess.AVAILABLE || state.value.isReadAsked) return
        val isReading = state.value.asking != null
        mutable.value = state.value.copy(isReadAsked = true)
        if (!isReading) load(debounce = false)
    }

    private fun load(debounce: Boolean) {
        if (state.value.access != TalkAccess.AVAILABLE) return
        val turn = ++generation
        request?.cancel()
        val query = state.value.query.takeIf { trimNodeWhitespace(it).isNotEmpty() }.orEmpty()
        // Under a read the person asked for, the failure before it stays said until a read succeeds.
        mutable.value = state.value.copy(asking = query, problem = state.value.problem.takeIf { state.value.isReadAsked },
            answer = if (query.isEmpty()) state.value.base else state.value.answer)
        request = scope.launch {
            if (debounce && query.isNotEmpty()) delay(debounceMillis)
            try {
                val answer = talkListReading(read(query))
                if (turn != generation) return@launch
                mutable.value = state.value.copy(answer = answer, asking = null, problem = null, isReadAsked = false,
                    base = if (query.isEmpty()) answer else state.value.base)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (failure: Exception) {
                if (turn == generation) failed(failure)
            }
        }
    }

    private fun failed(failure: Exception) {
        if (failure is ConversationHttpFailure && failure.status == 403) {
            close()
            return
        }
        val problem = when {
            failure is NodeFailure && failure.reason == Failure.TRANSPORT -> TalkProblem.UNREACHABLE
            failure is ConversationHttpFailure && failure.status in 400..499 -> TalkProblem.REFUSED
            else -> TalkProblem.OTHER
        }
        // The first answer failing leaves nothing read: unreadable, by the problem's name only, never the exception's words.
        val answer = state.value.answer.takeIf { it != Reading.Loading } ?: Reading.Unreadable(listOf(ReadFailure(problem.name)))
        mutable.value = state.value.copy(asking = null, problem = problem, answer = answer, isReadAsked = false)
    }

    override fun close() {
        generation++
        request?.cancel()
        mutable.value = TalkListState(access = TalkAccess.HIDDEN)
    }
}
