package agency.android.app.settings.voice

import agency.android.talk.voice.VoiceChoices
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.NoSuchFileException
import java.nio.file.StandardCopyOption

/** Local choices only. The app's no-backup directory is supplied by the host. */
internal class FileVoiceChoiceStore(private val directory: File,
    private val syncFile: (FileOutputStream) -> Unit = { it.fd.sync() }) : VoiceChoiceStore {
    private val target = File(directory, "voice-choices")
    override fun read(): String? = try {
        Files.newInputStream(target.toPath()).use { input ->
            // One extra byte distinguishes a valid record from an unbounded or trailing payload.
            val bytes = ByteArray(VoiceChoices.MAX_BYTES + 1)
            var size = 0
            while (size < bytes.size) {
                val count = input.read(bytes, size, bytes.size - size)
                if (count < 0) break
                size += count
            }
            bytes.decodeToString(0, size, throwOnInvalidSequence = true)
        }
    } catch (_: NoSuchFileException) { null }

    override fun write(value: String) {
        require(VoiceChoices.decode(value) != null)
        check(directory.isDirectory || directory.mkdirs())
        val temporary = File.createTempFile("voice-choices.", ".tmp", directory)
        try {
            FileOutputStream(temporary).use { it.write(value.toByteArray(Charsets.US_ASCII)); syncFile(it) }
            Files.move(temporary.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        } finally { Files.deleteIfExists(temporary.toPath()) }
    }
}
