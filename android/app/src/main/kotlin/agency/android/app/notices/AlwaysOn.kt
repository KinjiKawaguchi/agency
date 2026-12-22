package agency.android.app.notices

import android.content.Context
import java.io.File

/** Whether the person has switched the always-connected mode on: the file is there while it is on. Off until then, and off again after a disconnect. */
internal class AlwaysOnFile(private val file: File) {
    fun isOn(): Boolean = file.isFile

    fun set(isOn: Boolean) {
        if (isOn) {
            file.parentFile?.mkdirs()
            file.writeText("")
        } else file.delete()
    }
}

internal fun alwaysOnFile(context: Context) = AlwaysOnFile(File(noticeFolder(context), "always"))

/** The service runs only while the mode is on and there is a home to read. */
internal fun isAlwaysOnWanted(context: Context): Boolean = alwaysOnFile(context).isOn() && noticeHomeFile(context).read() != null
