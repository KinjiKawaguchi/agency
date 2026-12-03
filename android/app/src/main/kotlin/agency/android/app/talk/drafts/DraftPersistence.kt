package agency.android.app.talk.drafts

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.withContext

/** Suspending boundary: the editor never performs file operations on its own dispatcher. */
internal interface DraftPersistence {
    suspend fun read(scope: DraftScope): DraftSnapshot
    suspend fun write(previous: DraftSnapshot, text: String): DraftSnapshot?
    suspend fun replace(previous: DraftReplacement, text: String): DraftSnapshot?
}

internal class StoredDrafts(private val store: MessageDraftStore,
    private val io: CoroutineDispatcher) : DraftPersistence {
    override suspend fun read(scope: DraftScope) = withContext(io) { store.read(scope) }
    override suspend fun write(previous: DraftSnapshot, text: String) = withContext(io) { store.write(previous, text) }
    override suspend fun replace(previous: DraftReplacement, text: String) = withContext(io) { store.replaceUnreadable(previous, text) }
}
