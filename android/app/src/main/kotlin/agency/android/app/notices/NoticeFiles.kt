package agency.android.app.notices

import agency.android.client.node.NodeAddress
import java.io.File
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

private const val MOST_BYTES = 256 * 1024L

/** Writes a whole file or none of it: a read in the middle of a write, or after a crash, sees the old file. */
private fun File.writeWhole(text: String) {
    parentFile?.mkdirs()
    val temporary = File(parentFile, "$name.tmp")
    temporary.writeText(text, StandardCharsets.UTF_8)
    Files.move(temporary.toPath(), toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
}

private fun File.readBounded(): String? = takeIf { it.isFile && it.length() in 1..MOST_BYTES }?.readText(StandardCharsets.UTF_8)

/**
 * The origin of the home node the person signed in to, and nothing else: the one thing a job that runs while the app is closed needs to find the kept sign-in, which is kept for
 * each address and not listed. Private to the app, left out of backups, and removed with the sign-in.
 */
internal class NoticeHomeFile(private val file: File) {
    fun read(): NodeAddress? = try { file.readBounded()?.let { NodeAddress.parse(it.trim()) } } catch (_: Exception) { null }
    fun write(origin: String) = file.writeWhole(origin)
    fun clear() { file.delete() }
}

@Serializable
private data class ToldFile(
    val account: String, val requests: List<String>, val devices: List<String>, val replies: Map<String, Long>,
    /** Left out by an app that did not tell of held changes: what is there is then recorded and not told. */
    val heldChanges: List<String>? = null,
    /** Left out by an app that did not tell of team nodes: it told of none. */
    val teamNodes: List<String> = emptyList(),
)

/** What was told, for one home node and account. A file that cannot be read is no record: the next read only records what is there. */
internal class ToldFiles(private val file: File) {
    private val json = Json { ignoreUnknownKeys = false }

    fun read(): Told? = try {
        file.readBounded()?.let { json.decodeFromString<ToldFile>(it) }?.let {
            Told(it.account, it.requests.toSet(), it.devices.toSet(), it.replies, it.heldChanges?.toSet(), it.teamNodes.toSet())
        }
    } catch (_: Exception) { null }

    fun write(told: Told) = file.writeWhole(
        json.encodeToString(
            ToldFile(told.account, told.requests.sorted(), told.devices.sorted(), told.replies, told.heldChanges?.sorted(), told.teamNodes.sorted()),
        ),
    )
    fun clear() { file.delete() }
}
