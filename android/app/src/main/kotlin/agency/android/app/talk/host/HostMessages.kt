package agency.android.app.talk.host

import agency.android.app.enrollment.KeyScope
import agency.android.app.talk.drafts.*
import agency.android.app.talk.outbox.*
import agency.android.app.talk.signing.MessageSigningCancelled
import agency.android.app.talk.storage.*
import agency.android.client.node.*
import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Reading
import agency.android.client.talk.*
import agency.android.talk.composer.*
import java.time.Clock
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** The messages this app keeps for one connection, read from its own storage: no part of them is read alone. */
internal typealias KeptMessagesRead = Reading<List<KeptMessage>, Nothing>

private val KEPT_UNREADABLE: KeptMessagesRead = Reading.Unreadable(listOf(ReadFailure("the kept messages could not be read")))

/** One admitted connection owns every editor, signing operation and delivery timer. Main dispatcher only. */
internal class HostMessages(private val scope: KeyScope, parent: CoroutineScope,
    private val storage: HostTalkStorage, private val port: MessageHostPort, private val clock: Clock,
    private val io: CoroutineDispatcher, private val current: () -> Boolean, private val changed: () -> Unit,
) {
    private val job = SupervisorJob(parent.coroutineContext[Job])
    private val jobs = CoroutineScope(parent.coroutineContext + job)
    private val mutable = MutableStateFlow<KeptMessagesRead>(Reading.Loading)
    val state = mutable.asStateFlow()
    private val takenMutable = MutableStateFlow(emptyList<KeptMessage>())
    /** The messages the home node accepted whose conversation has not been read since: shown where they were written until the node's own copy is. */
    val taken = takenMutable.asStateFlow()
    private var editors: Map<ConversationKey, MessageDraftSession> = emptyMap()
    private var readiness: Map<String, MessageReadiness>? = null
    private var delivery: MessageDelivery? = null
    private val prompts = Mutex()
    private val wake = Channel<Unit>(Channel.CONFLATED)
    private var refreshing: Job? = null
    private var closed = false
    private var closingListeners: Map<Any, () -> Unit> = emptyMap()

    init {
        jobs.launch { for (signal in wake) deliverUntilWaiting() }
        refresh()
    }

    fun editor(key: ConversationKey, label: String): MessageDraftSession = editors[key] ?: run {
        check(live())
        val persistence = GuardedDrafts(storage, io, ::live)
        val draft = MessageDraftSession(MessageComposition(MessageScope(scope.origin, scope.account, key), label,
            readiness = readiness(key)), jobs, persistence)
        editors = editors + (key to draft)
        draft
    }

    fun submit(key: ConversationKey) {
        if (!live() || state.value !is Reading.Complete) return
        val draft = editors[key] ?: return
        val attempt = draft.begin() ?: return
        jobs.launch {
            val result = try {
                val signed = prompts.withLock { requireLive(); port.sign(attempt) }
                retain(signed)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: MessageSigningCancelled) { MessageCompletion.CANCELLED }
            catch (failure: NodeFailure) { if (failure.reason == Failure.NOT_ADMITTED)
                MessageCompletion.SIGN_IN else MessageCompletion.SIGNING_FAILED }
            catch (_: Exception) { MessageCompletion.SIGNING_FAILED }
            requireLive()
            draft.complete(attempt, result)
            if (result == MessageCompletion.KEPT) wake.trySend(Unit)
        }
    }

    private suspend fun retain(entry: KeptMessage): MessageCompletion = try {
        storage.access(::live) {
            requireNotNull(delivery).keep(entry)
            publish()
        }
        MessageCompletion.KEPT
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (_: Exception) { unreadable(); MessageCompletion.KEEPING_FAILED }

    /** A fresh admitted read is required before a sign-in hold may resume. */
    fun refresh() {
        if (!live() || refreshing?.isActive == true) return
        refreshing = jobs.launch {
            try {
                storage.access(::live) {
                    if (delivery == null) {
                        val initial = withContext(io) { storage.messages.read(scope) }
                        requireLive()
                        delivery = MessageDelivery(initial, storage.messages, ::live, port::authorized, port::send, clock, io)
                    }
                    publish()
                }
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { unreadable(); return@launch }
            try {
                readiness = port.refresh()
                requireLive()
                storage.access(::live) { requireNotNull(delivery).signedIn(); publish() }
                wake.trySend(Unit)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: MessageStoreUnavailable) { unreadable() }
            catch (failure: NodeFailure) { readiness = editors.keys.map { it.org }.associateWith {
                if (failure.reason == Failure.NOT_ADMITTED) MessageReadiness.SIGN_IN else MessageReadiness.UNAVAILABLE
            } }
            catch (_: Exception) { readiness = emptyMap() }
            updateEditors()
        }
    }

    /** Only a stopped queue retries its original signature. Unknown results require a new draft. */
    fun retry(document: String) = mutate {
        requireNotNull(delivery).retry(document)
        changed()
    }

    fun discard(document: String) = mutate { requireNotNull(delivery).discard(document) }

    fun writeAgain(document: String) = mutate {
        val entry = requireNotNull(delivery).entries().singleOrNull { it.document == document } ?: return@mutate
        if (entry.phase !in setOf(MessagePhase.REFUSED, MessagePhase.UNEXPECTED)) return@mutate
        val message = entry.content()
        editor(message.key, entry.agentLabel).edit(message.text)
        requireNotNull(delivery).discard(document)
    }

    /**
     * Only an authoritative copy of this exact signed message settles an unknown POST. A message the node accepted is shown from the conversation once it holds it,
     * and from here until then.
     */
    fun observed(conversation: Conversation) = mutate {
        val worker = requireNotNull(delivery)
        val held = conversation.entries.filter { it.kind == "message" }.map { it.id }.toSet()
        worker.settleTaken { it.content().let { message -> message.key == conversation.key && message.id in held } }
        worker.entries().filter { kept ->
            val message = kept.content()
            message.key == conversation.key && conversation.entries.any {
                it.kind == "message" && it.id == message.id && it.text == message.text
            }
        }.forEach { worker.discard(it.document) }
    }

    private fun mutate(action: suspend () -> Unit) {
        if (!live() || state.value !is Reading.Complete) return
        jobs.launch {
            try { storage.access(::live) { action(); publish() }; wake.trySend(Unit) }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { unreadable() }
        }
    }

    /** Unknown counts include unsaved edits, and every edit invalidates an open confirmation. */
    fun inspected(snapshot: TalkHomeSnapshot): TalkHomeSnapshot {
        val drafts = editors.values.map { it.state.value }
        val pending = drafts.any { it.composition.draft.isNotEmpty() && it.durableRevision != it.composition.revision }
        val revision = drafts.joinToString("|") { "${it.composition.session}:${it.composition.revision}" }
        return TalkHomeSnapshot(snapshot.messages,
            if (pending) null else snapshot.drafts, revision)
    }

    /** The caller joins this job before beginning durable retirement. */
    fun isOpen(): Boolean = live()
    fun onClosed(callback: () -> Unit): () -> Unit {
        if (closed) { callback(); return {} }
        val token = Any()
        closingListeners = closingListeners + (token to callback)
        return { closingListeners = closingListeners - token }
    }

    fun close(): Job {
        if (closed) return job
        closed = true
        val listeners = closingListeners.values
        closingListeners = emptyMap()
        listeners.forEach { try { it() } catch (_: RuntimeException) { /* Other resources must still close. */ } }
        editors.values.forEach { it.close() }
        job.cancel()
        wake.close()
        return job
    }

    private suspend fun deliverUntilWaiting() {
        while (live() && state.value is Reading.Complete) {
            val next = try {
                storage.access(::live) {
                    val worker = requireNotNull(delivery)
                    val advanced = worker.advance()
                    publish()
                    if (advanced) changed()
                    val at = worker.wakeAt()
                    // An unavailable signer is checked again on refresh or after a bounded pause.
                    at?.let { if (it > clock.millis()) it - clock.millis() else if (advanced) 1L else 60_000L }
                }
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { unreadable(); null }
            if (next == null) return
            withTimeoutOrNull(next) { wake.receive() }
        }
    }

    private suspend fun publish() {
        val worker = requireNotNull(delivery)
        takenMutable.value = worker.taken()
        mutable.value = Reading.Complete(worker.entries())
        updateEditors()
    }
    private fun unreadable() { delivery = null; takenMutable.value = emptyList(); mutable.value = KEPT_UNREADABLE; updateEditors() }
    private fun updateEditors() { editors.forEach { (key, editor) -> editor.readiness(readiness(key)) } }
    private fun readiness(key: ConversationKey): MessageReadiness = when {
        state.value is Reading.Unreadable -> MessageReadiness.KEPT_UNREADABLE
        state.value !is Reading.Complete -> MessageReadiness.READING
        (state.value as Reading.Complete).value.any { it.phase == MessagePhase.SIGN_IN } -> MessageReadiness.SIGN_IN
        readiness == null -> MessageReadiness.READING
        else -> readiness?.get(key.org) ?: MessageReadiness.UNAVAILABLE
    }
    private fun live() = !closed && job.isActive && current()
    private fun requireLive() { if (!live()) throw CancellationException() }
}
