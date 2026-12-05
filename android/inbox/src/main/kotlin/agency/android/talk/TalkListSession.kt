package agency.android.talk

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.talk.*
import agency.android.client.text.trimNodeWhitespace
import agency.android.client.reading.Reading
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class TalkAccess { AVAILABLE, UNAVAILABLE, HIDDEN }
enum class TalkProblem { UNREACHABLE, REFUSED, OTHER }

data class TalkListState(
    val access: TalkAccess = TalkAccess.AVAILABLE,
    val canSearch: Boolean = false,
    val canReadMarks: Boolean = false,
    val query: String = "",
    val base: ConversationList? = null,
    val answer: ConversationList? = null,
    val read: Reading<ConversationList, Nothing> = Reading.Loading,
    val problem: TalkProblem? = null,
)

/** Owned by one admitted account. Call on the UI dispatcher; close before changing accounts. */
class TalkListSession internal constructor(
    initial: TalkListState,
    private val scope: CoroutineScope,
    private val read: suspend (String) -> ConversationList,
    private val debounceMillis: Long = 300,
) : AutoCloseable {
    constructor(client: ConversationClient, scope: CoroutineScope) : this(
        TalkListState(access = when {
            client.isGuest -> TalkAccess.HIDDEN
            !client.available -> TalkAccess.UNAVAILABLE
            else -> TalkAccess.AVAILABLE
        }, canSearch = client.canSearch, canReadMarks = client.canMarkRead),
        scope,
        { query -> withContext(Dispatchers.IO) { if (query.isEmpty()) client.list() else client.search(query) } },
    )

    private val mutable = MutableStateFlow(initial)
    val state = mutable.asStateFlow()
    private var request: Job? = null
    private var generation = 0L

    init { refresh() }

    fun changeQuery(query: String) {
        if (!state.value.canSearch || state.value.base == null || query == state.value.query) return
        if (query.codePointCount(0, query.length) > 100 || query.codePoints().anyMatch { it in 0xD800..0xDFFF }) return
        mutable.value = state.value.copy(query = query)
        load(debounce = true)
    }

    /** The node's read-mark answer, never a count inferred from visible entries. */
    fun marked(key: ConversationKey, unread: Long) {
        if (state.value.access != TalkAccess.AVAILABLE || !state.value.canReadMarks) return
        require(unread in 0..4_294_967_295L)
        fun ConversationList.updated() = copy(agents = agents.map { if (it.key == key) it.copy(unread = unread) else it })
        mutable.value = state.value.copy(base = state.value.base?.updated(), answer = state.value.answer?.updated())
    }

    fun refresh() = load(debounce = false)

    private fun load(debounce: Boolean) {
        if (state.value.access != TalkAccess.AVAILABLE) return
        val turn = ++generation
        request?.cancel()
        val query = state.value.query.takeIf { trimNodeWhitespace(it).isNotEmpty() }.orEmpty()
        mutable.value = state.value.copy(read = Reading.Loading, problem = null,
            answer = if (query.isEmpty()) state.value.base else state.value.answer)
        request = scope.launch {
            if (debounce && query.isNotEmpty()) delay(debounceMillis)
            try {
                val answer = read(query)
                if (turn != generation) return@launch
                mutable.value = state.value.copy(answer = answer, read = Reading.Complete(answer),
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
        mutable.value = state.value.copy(read = Reading.Unreadable(emptyList()), problem = problem)
    }

    override fun close() {
        generation++
        request?.cancel()
        mutable.value = TalkListState(access = TalkAccess.HIDDEN, read = Reading.Unreadable(emptyList()))
    }
}
