package agency.android.app.settings.voice

import java.io.File
import java.io.FileOutputStream

/** Local choices only. The app's no-backup directory is supplied by the host. */
internal class FileVoiceChoiceStore(private val directory: File,
    private val syncFile: (FileOutputStream) -> Unit = { it.fd.sync() }) : VoiceChoiceStore {
    override fun read(): String? = null
    override fun write(value: String) = Unit
}
