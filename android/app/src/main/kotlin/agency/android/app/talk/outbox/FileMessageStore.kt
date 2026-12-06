package agency.android.app.talk.outbox

import agency.android.app.enrollment.KeyScope
import agency.android.app.talk.storage.HomeContents
import kotlinx.serialization.json.*
import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream
import java.util.UUID

internal fun androidMessageStore(context: Context): MessageStore =
    FileMessageStore(File(context.noBackupFilesDir, "message-outbox"))

/** A durable account queue. The same process-wide monitor covers every instance and home retirement. */
internal class FileMessageStore(directory: File, syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
    syncDirectory: (File) -> Unit = ::syncMessageDirectory) : MessageStore {
    private val files = MessageFiles(directory, syncFile, syncDirectory)

    override fun read(scope: KeyScope): MessageSnapshot = synchronized(lock) { messageStoreGuard {
        val generation = files.generation(scope.origin)
        load(scope, generation).snapshot(scope)
    } }

    override fun write(previous: MessageSnapshot, entries: List<KeptMessage>): MessageSnapshot? = synchronized(lock) { messageStoreGuard {
        val scope = previous.scope
        val generation = files.generation(scope.origin)
        if (generation != previous.generation) return@messageStoreGuard null
        val current = load(scope, generation)
        if (current.revision != previous.revision) return@messageStoreGuard null
        persist(scope, generation, entries.toList()).snapshot(scope)
    } }

    override fun inspectHome(origin: String): HomeContents = synchronized(lock) { messageStoreGuard {
        val generation = files.generation(origin)
        val records = files.records(origin, generation).map { file ->
            val record = messageStoreJson.decodeFromString<MessageRecord>(files.read(file)
                .decodeToString(throwOnInvalidSequence = true))
            val scope = KeyScope(origin, record.account)
            require(file == files.record(scope, generation))
            file.name to record.checked(scope, generation)
        }
        val ids = records.flatMap { (name, record) -> record.entries.map { entry ->
            val id = messageStoreJson.parseToJsonElement(entry.document).jsonObject
                .getValue("body").jsonObject.getValue("id").jsonPrimitive.content
            "$name:$id"
        } }.toSet()
        HomeContents(ids, generation + records.joinToString { (name, record) -> "$name:${record.revision}" })
    } }

    /** Confirmed disconnect must discard even unreadable records, without parsing them first. */
    override fun removeHome(origin: String) = synchronized(lock) { messageStoreGuard { files.retire(origin) } }

    private fun load(scope: KeyScope, generation: String): MessageRecord {
        val target = files.record(scope, generation)
        if (!files.exists(target)) return persist(scope, generation, emptyList())
        val bytes = files.read(target).decodeToString(throwOnInvalidSequence = true)
        return messageStoreJson.decodeFromString<MessageRecord>(bytes).checked(scope, generation)
    }

    private fun persist(scope: KeyScope, generation: String, entries: List<KeptMessage>): MessageRecord {
        val record = MessageRecord(1, scope.origin, scope.account, generation, UUID.randomUUID().toString(), entries)
            .checked(scope, generation)
        files.persist(files.record(scope, generation), messageStoreJson.encodeToString(record).toByteArray(Charsets.UTF_8))
        return record
    }

    private companion object { val lock = Any() }
}

private inline fun <T> messageStoreGuard(action: () -> T): T = try { action() }
catch (_: Exception) { throw MessageStoreUnavailable() }
catch (_: LinkageError) { throw MessageStoreUnavailable() }

private fun syncMessageDirectory(directory: File) {
    val descriptor = Os.open(directory.path, OsConstants.O_RDONLY, 0)
    try { Os.fsync(descriptor) } finally { Os.close(descriptor) }
}
