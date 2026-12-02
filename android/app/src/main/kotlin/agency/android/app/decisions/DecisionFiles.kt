package agency.android.app.decisions

import agency.android.app.enrollment.KeyScope
import agency.android.client.node.NodeAddress
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.StandardCopyOption
import java.security.MessageDigest

/** Home identity remains available even when an outbox's contents cannot be decoded. */
internal fun outboxHomePrefix(origin: String): String {
    require(NodeAddress.parse(origin).origin == origin)
    return "home." + MessageDigest.getInstance("SHA-256").digest(origin.toByteArray(Charsets.UTF_8))
        .joinToString("") { "%02x".format(it) } + "."
}

internal fun outboxFileName(scope: KeyScope) = outboxHomePrefix(scope.origin) + scope.alias + ".json"

/** A retirement marker prevents an unidentified legacy file from reviving a discarded decision. */
internal class DecisionFiles(private val directory: File,
    private val syncFile: (FileOutputStream) -> Unit,
    private val syncDirectory: (File) -> Unit) {
    fun current(scope: KeyScope) = File(directory, outboxFileName(scope))
    fun legacy(scope: KeyScope) = File(directory, scope.alias + ".json")
    private fun marker(origin: String) = File(directory, outboxHomePrefix(origin) + "retired")

    fun source(scope: KeyScope): File {
        if (Files.exists(current(scope).toPath(), LinkOption.NOFOLLOW_LINKS)) return current(scope)
        if (Files.exists(marker(scope.origin).toPath(), LinkOption.NOFOLLOW_LINKS)) {
            removeLegacy(scope)
            return current(scope)
        }
        return legacy(scope)
    }

    fun removeLegacy(scope: KeyScope) {
        if (Files.deleteIfExists(legacy(scope).toPath())) syncDirectory(directory)
    }

    private fun pending(origin: String) = File(directory, outboxHomePrefix(origin) + "retiring")

    fun isRetiring(origin: String) = Files.exists(pending(origin).toPath(), LinkOption.NOFOLLOW_LINKS)

    fun beginRetirement(origin: String) {
        val target = pending(origin)
        if (!directory.exists()) {
            require(directory.mkdirs())
            syncDirectory(checkNotNull(directory.parentFile))
        }
        require(!Files.isSymbolicLink(target.toPath()))
        FileOutputStream(target).use(syncFile)
        syncDirectory(directory)
    }

    fun completeRetirement(origin: String) {
        Files.move(pending(origin).toPath(), marker(origin).toPath(),
            StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        syncDirectory(directory)
    }
}
