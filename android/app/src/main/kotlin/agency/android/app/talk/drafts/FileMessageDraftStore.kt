package agency.android.app.talk.drafts

import agency.android.app.talk.storage.HomeContents
import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream

internal fun androidMessageDraftStore(context: Context): MessageDraftStore =
    FileMessageDraftStore(File(context.noBackupFilesDir, "message-drafts"))

/** Single-process, atomic conversation files. A bad read is a failure, never an empty draft. */
internal class FileMessageDraftStore(directory: File,
    syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
    syncDirectory: (File) -> Unit = ::syncDraftDirectory) : MessageDraftStore {
    private val files = DraftFiles(directory, syncFile, syncDirectory)

    override fun read(scope: DraftScope): DraftSnapshot = synchronized(lock) { guarded {
        val generation = files.generation(scope.owner.origin)
        val record = load(scope, generation)
        DraftSnapshot(scope, record?.text() ?: "", generation, record?.revision)
    } }

    override fun write(previous: DraftSnapshot, text: String): DraftSnapshot? = synchronized(lock) { guarded {
        val scope = previous.scope
        val generation = files.generation(scope.owner.origin)
        if (previous.generation != generation) return@guarded null
        val current = load(scope, generation)
        if (previous.revision != current?.revision) return@guarded null
        persist(scope, generation, text)
    } }

    /** Only an explicit edit may replace an unreadable record; a repaired record wins over late edits. */
    override fun replaceUnreadable(previous: DraftReplacement, text: String): DraftSnapshot? = synchronized(lock) { guarded {
        val scope = previous.scope
        val generation = files.generation(scope.owner.origin)
        if (previous.generation != generation) return@guarded null
        val unreadable = try { load(scope, generation); false } catch (_: DraftUnreadable) { true }
        if (!unreadable) return@guarded null
        persist(scope, generation, text)
    } }

    override fun inspectHome(origin: String): HomeContents = synchronized(lock) { guarded {
        val generation = files.generation(origin)
        val records = files.records(origin, generation).map { file ->
            val document = draftJson.decodeFromString<DraftDocument>(files.read(file)
                .decodeToString(throwOnInvalidSequence = true)).checked(origin)
            require(document.generation == generation)
            val record = document.records.single()
            require(file == files.record(record.scope(origin), generation))
            file.name to record
        }
        HomeContents(records.filter { it.second.text().isNotEmpty() }.map { it.first }.toSet(),
            generation + records.joinToString { (name, record) -> "$name:${record.revision}" })
    } }

    /** Rotate first: interrupted cleanup can never make retired files visible after reopening. */
    override fun removeHome(origin: String) = synchronized(lock) { guarded { files.retire(origin) } }

    private fun load(scope: DraftScope, generation: String): DraftRecord? {
        val target = files.record(scope, generation)
        if (!files.exists(target)) return null
        return try {
            val bytes = files.read(target)
            val document = draftJson.decodeFromString<DraftDocument>(bytes.decodeToString(throwOnInvalidSequence = true))
                .checked(scope.owner.origin)
            require(document.generation == generation)
            document.records.single().also { require(it.matches(scope)) }
        } catch (_: Exception) { throw DraftUnreadable(DraftReplacement(scope, generation)) }
    }

    private fun persist(scope: DraftScope, generation: String, text: String): DraftSnapshot {
        val record = DraftRecord.from(scope, text)
        val document = DraftDocument(scope.owner.origin, generation, listOf(record), 1).checked(scope.owner.origin)
        files.persist(files.record(scope, generation), draftJson.encodeToString(document).toByteArray(Charsets.UTF_8))
        return DraftSnapshot(scope, text, generation, record.revision)
    }

    private companion object { val lock = Any() }
}

private inline fun <T> guarded(action: () -> T): T = try { action() }
catch (unreadable: DraftUnreadable) { throw unreadable }
catch (_: Exception) { throw DraftUnavailable() }

private fun syncDraftDirectory(directory: File) {
    val descriptor = Os.open(directory.path, OsConstants.O_RDONLY, 0)
    try { Os.fsync(descriptor) } finally { Os.close(descriptor) }
}
