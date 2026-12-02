package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.time.Clock
import java.io.FileOutputStream
import java.io.ByteArrayOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.nio.file.NoSuchFileException
import java.nio.file.LinkOption
import java.nio.file.attribute.BasicFileAttributes
import kotlinx.serialization.Serializable

internal interface DecisionStore {
    fun removeHome(origin: String)
    fun remove(scope: KeyScope)
    fun read(scope: KeyScope): List<KeptDecision>
    fun write(scope: KeyScope, entries: List<KeptDecision>)
    fun update(scope: KeyScope, change: (List<KeptDecision>) -> List<KeptDecision>)
}

internal fun androidDecisionStore(context: Context): DecisionStore = FileDecisionStore(
    File(context.noBackupFilesDir, "decisions"),
)

private const val MAX_DECISIONS = 50
private const val MAX_OUTBOX_BYTES = 4 * 1024 * 1024
@Serializable private data class OutboxFile(val version: Int = 1, val entries: List<KeptDecision>)

/** One atomic file per canonical home/account. A failed read is never an empty queue. */
internal class FileDecisionStore(private val directory: File,
    private val syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
    private val clock: Clock = Clock.systemUTC(),
    private val syncDirectory: (File) -> Unit = ::syncDecisionDirectory) : DecisionStore {
    override fun read(scope: KeyScope): List<KeptDecision> = synchronized(lock) { outboxGuard {
        val file = file(scope)
        val attributes = try { Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS) }
        catch (_: NoSuchFileException) { return@outboxGuard emptyList() }
        require(attributes.isRegularFile && attributes.size() <= MAX_OUTBOX_BYTES)
        val bytes = readBounded(file)
        val saved = keptJson.decodeFromString<OutboxFile>(bytes.decodeToString(throwOnInvalidSequence = true))
        require(saved.version == 1)
        checkEntries(scope, saved.entries)
        val retained = saved.entries.filterNot { it.expired(clock.instant()) }
        if (retained != saved.entries) write(scope, retained)
        retained
    } }

    override fun write(scope: KeyScope, entries: List<KeptDecision>) = synchronized(lock) { outboxGuard {
        checkEntries(scope, entries)
        val retained = entries.filterNot { it.expired(clock.instant()) }
        if (retained.isEmpty()) return@outboxGuard remove(scope)
        val bytes = keptJson.encodeToString(OutboxFile(entries = retained)).toByteArray(Charsets.UTF_8)
        require(bytes.size <= MAX_OUTBOX_BYTES)
        if (!directory.exists()) {
            require(directory.mkdirs())
            syncDirectory(checkNotNull(directory.parentFile))
        }
        val target = file(scope)
        val temporary = File.createTempFile("decision-", ".tmp", directory)
        try {
            FileOutputStream(temporary).use { stream -> stream.write(bytes); syncFile(stream) }
            Files.move(temporary.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            syncDirectory(directory)
        } finally { temporary.delete() }
    } }

    override fun remove(scope: KeyScope) = synchronized(lock) { outboxGuard {
        Files.deleteIfExists(file(scope).toPath())
        if (directory.exists()) syncDirectory(directory)
    } }

    /** Recovery may know the home but not the encrypted account. Validate ownership before removal. */
    override fun removeHome(origin: String) = synchronized(lock) { outboxGuard {
        require(agency.android.client.node.NodeAddress.parse(origin).origin == origin)
        if (!directory.exists()) return@outboxGuard
        val files = checkNotNull(directory.listFiles()).filter { it.name.endsWith(".json") }
        val matching = files.mapNotNull { file ->
            val attributes = Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
            require(attributes.isRegularFile && attributes.size() <= MAX_OUTBOX_BYTES)
            val saved = keptJson.decodeFromString<OutboxFile>(readBounded(file).decodeToString(throwOnInvalidSequence = true))
            require(saved.version == 1)
            val scope = checkNotNull(saved.entries.firstOrNull()?.scope)
            checkEntries(scope, saved.entries)
            require(file.name == scope.alias + ".json")
            scope.takeIf { it.origin == origin }
        }
        matching.forEach(::remove)
    } }

    override fun update(scope: KeyScope, change: (List<KeptDecision>) -> List<KeptDecision>) = synchronized(lock) {
        write(scope, change(read(scope)))
    }

    private companion object { val lock = Any() }

    private fun file(scope: KeyScope): File = File(directory, scope.alias + ".json")

    private fun readBounded(file: File): ByteArray = file.inputStream().use { input ->
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            require(output.size() + count <= MAX_OUTBOX_BYTES)
            output.write(buffer, 0, count)
        }
        output.toByteArray()
    }

    private fun checkEntries(scope: KeyScope, entries: List<KeptDecision>) {
        require(entries.size <= MAX_DECISIONS && entries.map { it.commandId }.distinct().size == entries.size)
        entries.forEach { entry ->
            require(entry.scope == scope)
            require(keptJson.encodeToString(entry).toByteArray(Charsets.UTF_8).size <= MAX_KEPT_DECISION_BYTES)
        }
    }
}

private fun syncDecisionDirectory(directory: File) {
    val descriptor = Os.open(directory.path, OsConstants.O_RDONLY, 0)
    try { Os.fsync(descriptor) } finally { Os.close(descriptor) }
}
