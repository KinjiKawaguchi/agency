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
import kotlinx.serialization.json.*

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
    private val paths = DecisionFiles(directory, syncFile, syncDirectory)

    override fun read(scope: KeyScope): List<KeptDecision> = synchronized(lock) { outboxGuard {
        finishRetirement(scope.origin)
        val file = paths.source(scope)
        val attributes = try { Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS) }
        catch (_: NoSuchFileException) { return@outboxGuard emptyList() }
        require(attributes.isRegularFile && attributes.size() <= MAX_OUTBOX_BYTES)
        val bytes = readBounded(file)
        val saved = keptJson.decodeFromString<OutboxFile>(bytes.decodeToString(throwOnInvalidSequence = true))
        require(saved.version == 1)
        checkEntries(scope, saved.entries)
        val retained = saved.entries.filterNot { it.expired(clock.instant()) }
        if (retained != saved.entries || file != paths.current(scope)) write(scope, retained)
        retained
    } }

    override fun write(scope: KeyScope, entries: List<KeptDecision>) = synchronized(lock) { outboxGuard {
        finishRetirement(scope.origin)
        checkEntries(scope, entries)
        val retained = entries.filterNot { it.expired(clock.instant()) }
        if (retained.isEmpty()) return@outboxGuard remove(scope)
        val bytes = keptJson.encodeToString(OutboxFile(entries = retained)).toByteArray(Charsets.UTF_8)
        require(bytes.size <= MAX_OUTBOX_BYTES)
        if (!directory.exists()) {
            require(directory.mkdirs())
            syncDirectory(checkNotNull(directory.parentFile))
        }
        val target = paths.current(scope)
        val temporary = File.createTempFile("decision-", ".tmp", directory)
        try {
            FileOutputStream(temporary).use { stream -> stream.write(bytes); syncFile(stream) }
            Files.move(temporary.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            syncDirectory(directory)
            paths.removeLegacy(scope)
        } finally { temporary.delete() }
    } }

    override fun remove(scope: KeyScope) = synchronized(lock) { outboxGuard {
        finishRetirement(scope.origin)
        paths.removeLegacy(scope)
        Files.deleteIfExists(paths.current(scope).toPath())
        if (directory.exists()) syncDirectory(directory)
    } }

    /** Validate only this home's namespace; an unrelated damaged file cannot block recovery. */
    override fun removeHome(origin: String) = synchronized(lock) { outboxGuard {
        finishRetirement(origin)
        val prefix = outboxHomePrefix(origin)
        homeFiles().filter { it.name.startsWith(prefix) && it.name.endsWith(".json") }.forEach { file ->
            val saved = readOutbox(file)
            val scope = checkNotNull(saved.entries.firstOrNull()?.scope)
            require(scope.origin == origin && file.name == outboxFileName(scope))
            checkEntries(scope, saved.entries)
        }
        paths.beginRetirement(origin)
        finishRetirement(origin)
    } }

    /** The durable intent covers every account at this home, even after process loss. */
    private fun finishRetirement(origin: String) {
        if (!paths.isRetiring(origin)) return
        val prefix = outboxHomePrefix(origin)
        val files = homeFiles()
        val current = files.filter { it.name.startsWith(prefix) && it.name.endsWith(".json") }
        val legacy = files.filter { it.name.startsWith("agency.device.") && it.name.endsWith(".json") }
            .mapNotNull { legacyScope(it, origin) }.map(paths::legacy)
        for (file in current + legacy) {
            Files.deleteIfExists(file.toPath())
            syncDirectory(directory)
        }
        paths.completeRetirement(origin)
    }

    private fun homeFiles(): List<File> =
        if (directory.exists()) checkNotNull(directory.listFiles()).toList() else emptyList()

    private fun readOutbox(file: File): OutboxFile {
        val attributes = Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
        require(attributes.isRegularFile && attributes.size() <= MAX_OUTBOX_BYTES)
        val saved = keptJson.decodeFromString<OutboxFile>(readBounded(file).decodeToString(throwOnInvalidSequence = true))
        require(saved.version == 1)
        return saved
    }

    private fun legacyScope(file: File, origin: String): KeyScope? {
        // Legacy names have no home identity. Unidentifiable files stay unreadable, behind the retirement marker.
        val scope = try {
            val attributes = Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
            if (!attributes.isRegularFile || attributes.size() > MAX_OUTBOX_BYTES) return null
            val entry = keptJson.parseToJsonElement(readBounded(file).decodeToString(throwOnInvalidSequence = true))
                .jsonObject.getValue("entries").jsonArray.first().jsonObject
            if (entry.getValue("home").jsonPrimitive.content != origin) return null
            KeyScope(origin, entry.getValue("account").jsonPrimitive.content)
        } catch (_: Exception) { return null }
        if (file.name != scope.alias + ".json") return null
        return try {
            checkEntries(scope, readOutbox(file).entries)
            scope
        } catch (_: Exception) { null }
    }

    override fun update(scope: KeyScope, change: (List<KeptDecision>) -> List<KeptDecision>) = synchronized(lock) {
        write(scope, change(read(scope)))
    }

    private companion object { val lock = Any() }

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
