package agency.android.app.talk.outbox

import agency.android.app.enrollment.KeyScope
import agency.android.client.node.NodeAddress
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.NoSuchFileException
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.BasicFileAttributes
import java.security.MessageDigest
import java.util.UUID

internal const val MAX_MESSAGE_STORE_BYTES = 4 * 1024 * 1024

/** Only the store's shared monitor may enter this private, single-process namespace. */
internal class MessageFiles(private val directory: File, private val syncFile: (FileOutputStream) -> Unit,
    private val syncDirectory: (File) -> Unit) {
    fun generation(origin: String): String {
        val marker = marker(origin)
        val generation = if (exists(marker)) read(marker).decodeToString(throwOnInvalidSequence = true).also {
            require(isMessageRevision(it))
        } else {
            require(!directory.exists() || files().none { it.name.startsWith(prefix(origin)) && it.extension == "json" })
            UUID.randomUUID().toString().also { persist(marker, it.toByteArray()) }
        }
        // Also completes a directory sync that may have failed after an earlier rename.
        syncDirectory(directory)
        prune(origin, generation)
        return generation
    }

    fun retire(origin: String) {
        val generation = UUID.randomUUID().toString()
        persist(marker(origin), generation.toByteArray())
        prune(origin, generation)
    }

    fun record(scope: KeyScope, generation: String): File =
        File(directory, "${prefix(scope.origin)}$generation.${hash(scope.account)}.json")

    fun records(origin: String, generation: String): List<File> =
        checkNotNull(directory.listFiles()).filter {
            it.name.startsWith("${prefix(origin)}$generation.") && it.extension == "json"
        }.sortedBy { it.name }

    fun exists(file: File): Boolean = try {
        Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
        true
    } catch (_: NoSuchFileException) { false }

    fun read(file: File): ByteArray {
        val attributes = Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
        require(attributes.isRegularFile && attributes.size() <= MAX_MESSAGE_STORE_BYTES)
        return file.inputStream().use { input ->
            val output = ByteArrayOutputStream()
            val buffer = ByteArray(8192)
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                require(output.size() + count <= MAX_MESSAGE_STORE_BYTES)
                output.write(buffer, 0, count)
            }
            output.toByteArray()
        }
    }

    fun persist(target: File, bytes: ByteArray) {
        require(bytes.size <= MAX_MESSAGE_STORE_BYTES)
        if (!directory.exists()) {
            require(directory.mkdirs())
            syncDirectory(checkNotNull(directory.parentFile))
        }
        val temporary = File.createTempFile(target.name + ".", ".tmp", directory)
        try {
            FileOutputStream(temporary).use { it.write(bytes); syncFile(it) }
            Files.move(temporary.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            syncDirectory(directory)
        } finally { Files.deleteIfExists(temporary.toPath()) }
    }

    private fun marker(origin: String) = File(directory, "${prefix(origin)}generation")
    private fun files() = checkNotNull(directory.listFiles()).toList()
    private fun prune(origin: String, generation: String) {
        val prefix = prefix(origin)
        val obsolete = files().filter {
            it.name.startsWith(prefix) && (it.extension == "tmp" ||
                (it.extension == "json" && !it.name.startsWith("$prefix$generation.")))
        }
        obsolete.forEach { Files.delete(it.toPath()) }
        if (obsolete.isNotEmpty()) syncDirectory(directory)
    }

    private fun prefix(origin: String): String {
        require(origin == NodeAddress.parse(origin).origin)
        return "home.${hash(origin)}."
    }
}

private fun hash(value: String): String = MessageDigest.getInstance("SHA-256")
    .digest(value.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }

internal fun isMessageRevision(value: String): Boolean = UUID.fromString(value).toString() == value
