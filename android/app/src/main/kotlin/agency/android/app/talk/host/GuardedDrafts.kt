package agency.android.app.talk.host

import agency.android.app.talk.drafts.*
import agency.android.app.talk.storage.HostTalkStorage
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.withContext

/** The same gate protects inspection, delivery and every draft write. */
internal class GuardedDrafts(private val storage: HostTalkStorage, private val io: CoroutineDispatcher,
    private val current: () -> Boolean) : DraftPersistence {
    override suspend fun read(scope: DraftScope) = storage.access(current) { withContext(io) { storage.drafts.read(scope) } }
    override suspend fun write(previous: DraftSnapshot, text: String) = storage.access(current) {
        withContext(io) { storage.drafts.write(previous, text) }
    }
    override suspend fun replace(previous: DraftReplacement, text: String) = storage.access(current) {
        withContext(io) { storage.drafts.replaceUnreadable(previous, text) }
    }
}
