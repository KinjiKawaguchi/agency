package agency.android.app.talk.outbox

import agency.android.client.talk.MessageSendResult
import java.time.Clock
import kotlinx.coroutines.CoroutineDispatcher

/** One controller is owned by one admitted home/account session. */
internal class MessageDelivery(
    initial: MessageSnapshot, store: MessageStore, current: () -> Boolean,
    authorized: suspend (KeptMessage) -> Boolean,
    send: suspend (KeptMessage) -> MessageSendResult,
    clock: Clock, io: CoroutineDispatcher,
) {
    suspend fun keep(entry: KeptMessage): Unit = error("Not implemented")
    suspend fun entries(): List<KeptMessage> = error("Not implemented")
    suspend fun advance(): Boolean = error("Not implemented")
    suspend fun retry(document: String): Boolean = error("Not implemented")
    suspend fun signedIn(): Unit = error("Not implemented")
    suspend fun discard(document: String): Unit = error("Not implemented")
    suspend fun wakeAt(): Long? = error("Not implemented")
}
