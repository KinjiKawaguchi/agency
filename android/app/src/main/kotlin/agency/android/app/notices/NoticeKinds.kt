package agency.android.app.notices

import java.io.File
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** The kinds of notice the person can turn off, each under the name it is kept by, which is the node's name of the kind (`events` of a push registration). */
internal enum class NoticeKind(val storedName: String) {
    REPLY("reply"), REQUEST("request"), DEVICE("device"), HELD_CHANGE("root"), TEAM_NODE("teamNode")
}

internal val Notice.kind: NoticeKind
    get() = when (this) {
        is Notice.Reply -> NoticeKind.REPLY
        is Notice.Request -> NoticeKind.REQUEST
        is Notice.Device -> NoticeKind.DEVICE
        is Notice.HeldChange -> NoticeKind.HELD_CHANGE
        is Notice.TeamNode -> NoticeKind.TEAM_NODE
    }

private const val MOST_BYTES = 1024L

/**
 * The kinds turned off, one name on each line, kept on the device. It belongs to the device and not to a sign-in: a sign-out keeps it, so that another sign-in does not turn a
 * kind on. A kind the file does not name is on, so a new kind is on until it is turned off; a file that is missing or cannot be read names none.
 */
internal class NoticeKindsFile(private val file: File) {
    private fun off(): Set<NoticeKind> = try {
        val names = if (file.isFile && file.length() <= MOST_BYTES) file.readLines(StandardCharsets.UTF_8).toSet() else emptySet()
        NoticeKind.entries.filter { it.storedName in names }.toSet()
    } catch (_: Exception) { emptySet() }

    fun on(): Set<NoticeKind> = NoticeKind.entries.toSet() - off()

    fun set(kind: NoticeKind, isOn: Boolean) {
        val next = if (isOn) off() - kind else off() + kind
        file.parentFile?.mkdirs()
        val temporary = File(file.parentFile, "${file.name}.tmp")
        temporary.writeText(next.map { it.storedName }.sorted().joinToString("\n"), StandardCharsets.UTF_8)
        Files.move(temporary.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
    }
}
