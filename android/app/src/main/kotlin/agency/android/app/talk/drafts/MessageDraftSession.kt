package agency.android.app.talk.drafts

import agency.android.app.enrollment.KeyScope
import agency.android.talk.composer.*
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

internal data class MessageDraftState(val composition: MessageComposition,
    val saveFailed: Boolean = false, val unreadable: Boolean = false, val durableRevision: Long? = null) {
    override fun toString(): String = "MessageDraftState"
}

/** Main-dispatcher owner of one editor. Its single worker serializes reads, recovery and writes. */
internal class MessageDraftSession(initial: MessageComposition, jobs: CoroutineScope,
    private val persistence: DraftPersistence) {
    private val scope = DraftScope(KeyScope(initial.scope.home, initial.scope.account), initial.scope.conversation)
    private val mutable = MutableStateFlow(MessageDraftState(initial))
    val state = mutable.asStateFlow()
    private val changes = Channel<Unit>(Channel.CONFLATED)
    private var ticket: Ticket = Ticket.Missing
    private var closed = false
    private val worker: Job

    init {
        require(initial.draft.isEmpty() && initial.revision == 0L && initial.submission == null)
        worker = jobs.launch {
            read(restore = true)
            for (change in changes) save()
        }
    }

    fun edit(text: String) {
        if (!closed) change(state.value.composition.edit(text))
    }

    fun readiness(value: MessageReadiness) {
        if (!closed) change(state.value.composition.copy(readiness = value))
    }

    fun begin(): MessageSubmission? {
        if (closed) return null
        val step = state.value.composition.begin()
        change(step.state)
        return step.submission
    }

    fun complete(attempt: MessageSubmission, result: MessageCompletion) {
        if (!closed) change(state.value.composition.complete(attempt, result))
    }

    /** Retain this session across navigation; close only when its admitted connection ends. */
    fun close() {
        closed = true
        changes.close()
        worker.cancel()
    }

    private fun change(next: MessageComposition) {
        val edited = next.revision != state.value.composition.revision
        mutable.value = state.value.copy(composition = next)
        if (edited) changes.trySend(Unit)
    }

    private suspend fun read(restore: Boolean) {
        val found = try {
            val saved = persistence.read(scope)
            require(saved.scope == scope)
            Ticket.Read(saved)
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (unreadable: DraftUnreadable) {
            if (unreadable.replacement.scope == scope) Ticket.Replace(unreadable.replacement) else Ticket.Missing
        } catch (_: Exception) { Ticket.Missing }
        currentCoroutineContext().ensureActive()
        if (closed) return
        ticket = found
        val composition = state.value.composition
        mutable.value = state.value.copy(unreadable = found is Ticket.Replace,
            durableRevision = if (restore && composition.revision == 0L && found is Ticket.Read) 0L else state.value.durableRevision,
            composition = if (restore && composition.revision == 0L && found is Ticket.Read)
                composition.copy(draft = found.saved.text) else composition)
    }

    private suspend fun save() {
        val draft = state.value.composition
        if (ticket == Ticket.Missing) read(restore = false)
        if (closed) return
        val saved = try {
            val result = when (val previous = ticket) {
                is Ticket.Read -> persistence.write(previous.saved, draft.draft)
                is Ticket.Replace -> persistence.replace(previous.permission, draft.draft)
                Ticket.Missing, Ticket.Stale -> throw DraftUnavailable()
            }
            if (result == null) ticket = Ticket.Stale
            else require(result.scope == scope)
            result
        } catch (cancelled: CancellationException) { throw cancelled }
        catch (_: Exception) { null }
        currentCoroutineContext().ensureActive()
        if (closed) return
        if (saved == null) mutable.value = state.value.copy(saveFailed = true)
        else {
            ticket = Ticket.Read(saved)
            mutable.value = state.value.copy(unreadable = false, durableRevision = draft.revision,
                saveFailed = if (state.value.composition.revision == draft.revision) false else state.value.saveFailed)
        }
    }

    private sealed interface Ticket {
        data object Missing : Ticket
        data object Stale : Ticket
        class Read(val saved: DraftSnapshot) : Ticket
        class Replace(val permission: DraftReplacement) : Ticket
    }
}
