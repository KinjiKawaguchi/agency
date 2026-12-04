package agency.android.app.talk.drafts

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

/** All operations run under the store's monitor, including cleanup of interrupted writes. */
internal class DraftFiles(private val directory: File, private val syncFile: (FileOutputStream) -> Unit,
    private val syncDirectory: (File) -> Unit) {
    fun generation(origin: String): String {
        val marker = marker(origin)
        val generation = if (exists(marker)) read(marker).decodeToString(throwOnInvalidSequence = true).also {
            require(UUID.fromString(it).toString() == it)
        } else {
            require(!directory.exists() || checkNotNull(directory.listFiles()).none {
                it.name.startsWith(prefix(origin)) && it.extension == "json"
            })
            UUID.randomUUID().toString().also { persist(marker, it.toByteArray()) }
        }
        prune(origin, generation)
        return generation
    }

    fun retire(origin: String) {
        val next = UUID.randomUUID().toString()
        persist(marker(origin), next.toByteArray())
        prune(origin, next)
    }

    fun record(scope: DraftScope, generation: String): File {
        val key = listOf(scope.owner.account, scope.conversation.org, scope.conversation.team,
            scope.conversation.talkWith).joinToString("\n")
        return File(directory, "${prefix(scope.owner.origin)}$generation.${hash(key)}.json")
    }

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
        require(attributes.isRegularFile && attributes.size() <= MAX_DRAFT_BYTES)
        return file.inputStream().use { input ->
            val output = ByteArrayOutputStream()
            val buffer = ByteArray(8192)
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                require(output.size() + count <= MAX_DRAFT_BYTES)
                output.write(buffer, 0, count)
            }
            output.toByteArray()
        }
    }

    fun persist(target: File, bytes: ByteArray) {
        require(bytes.size <= MAX_DRAFT_BYTES)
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
    private fun prefix(origin: String): String {
        require(origin == NodeAddress.parse(origin).origin)
        return "home.${hash(origin)}."
    }

    private fun prune(origin: String, generation: String) {
        val prefix = prefix(origin)
        val obsolete = checkNotNull(directory.listFiles()).filter {
            it.name.startsWith(prefix) && (it.name.endsWith(".tmp") ||
                (it.name.endsWith(".json") && !it.name.startsWith("$prefix$generation.")))
        }
        obsolete.forEach { Files.delete(it.toPath()) }
        if (obsolete.isNotEmpty()) syncDirectory(directory)
    }
}

private fun hash(value: String) = MessageDigest.getInstance("SHA-256").digest(value.toByteArray(Charsets.UTF_8))
    .joinToString("") { "%02x".format(it) }
