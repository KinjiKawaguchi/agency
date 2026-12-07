package agency.android.app.talk.storage

import agency.android.client.node.NodeAddress
import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.NoSuchFileException
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.BasicFileAttributes
import java.security.MessageDigest

internal fun androidTalkRetirements(context: Context) =
    FileTalkRetirements(File(context.noBackupFilesDir, "talk-retirements"))

/** Durable intent spans credential, message and draft retirement in one app process. */
internal class FileTalkRetirements(private val directory: File,
    private val syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
    private val syncDirectory: (File) -> Unit = ::syncRetirementDirectory) {
    fun begin(origin: String) = synchronized(lock) { guarded {
        val target = record(origin)
        if (!directory.exists()) require(directory.mkdirs())
        syncDirectory(checkNotNull(directory.parentFile))
        if (exists(target)) {
            require(read(target) == origin)
            syncDirectory(directory)
        } else persist(target, origin.toByteArray(Charsets.UTF_8))
    } }

    fun pending(): Set<String> = synchronized(lock) { guarded {
        if (!exists(directory)) return@guarded emptySet()
        require(directory.isDirectory)
        // Finish a prior rename whose directory sync failed before trying any deletion.
        syncDirectory(checkNotNull(directory.parentFile))
        syncDirectory(directory)
        checkNotNull(directory.listFiles()).filter { it.extension == "pending" }.sortedBy { it.name }
            .map { file -> read(file).also { require(file == record(it)) } }.toSet()
    } }

    fun complete(origin: String) = synchronized(lock) { guarded {
        Files.delete(record(origin).toPath())
        syncDirectory(directory)
    } }

    private fun record(origin: String): File {
        require(origin.toByteArray(Charsets.UTF_8).size <= MAX_ORIGIN_BYTES)
        require(NodeAddress.parse(origin).origin == origin)
        val hash = MessageDigest.getInstance("SHA-256").digest(origin.toByteArray(Charsets.UTF_8))
            .joinToString("") { "%02x".format(it) }
        return File(directory, "$hash.pending")
    }

    private fun read(file: File): String {
        val attributes = Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
        require(attributes.isRegularFile && attributes.size() <= MAX_ORIGIN_BYTES)
        return file.inputStream().use { input ->
            val bytes = ByteArray(MAX_ORIGIN_BYTES + 1)
            var count = 0
            while (count < bytes.size) {
                val read = input.read(bytes, count, bytes.size - count)
                if (read < 0) break
                count += read
            }
            require(count <= MAX_ORIGIN_BYTES)
            bytes.copyOf(count).decodeToString(throwOnInvalidSequence = true)
        }
    }

    private fun persist(target: File, bytes: ByteArray) {
        val temporary = File.createTempFile(target.name + ".", ".tmp", directory)
        try {
            FileOutputStream(temporary).use { it.write(bytes); syncFile(it) }
            Files.move(temporary.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            syncDirectory(directory)
        } finally { Files.deleteIfExists(temporary.toPath()) }
    }

    private fun exists(file: File): Boolean = try {
        Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
        true
    } catch (_: NoSuchFileException) { false }

    private companion object {
        val lock = Any()
        const val MAX_ORIGIN_BYTES = 2048
    }
}

private inline fun <T> guarded(action: () -> T): T = try { action() }
catch (_: Exception) { throw TalkRetirementIncomplete() }

private fun syncRetirementDirectory(directory: File) {
    val descriptor = Os.open(directory.path, OsConstants.O_RDONLY, 0)
    try { Os.fsync(descriptor) } finally { Os.close(descriptor) }
}
