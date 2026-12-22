package agency.android.app.notices

import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.androidCredentialStore
import android.content.Context
import java.util.concurrent.Executor
import java.util.concurrent.Executors

/** What the host does about the notices when a sign-in is made and when it ends. */
internal interface HostNotices {
    fun signedIn(origin: String)
    fun signedOut()

    /**
     * The home that a tap on a notice may connect to when the app is not connected: the origin the notices were set up for, when the sign-in kept for it is still there. When
     * the files of the notices name a home whose kept sign-in is gone, they are removed and there is none. Reads files, so not on the main thread.
     */
    fun keptHome(): String?
}

/**
 * Keeps the home's origin, and what was told, for as long as the sign-in lasts, and runs the job. The files are written off the main thread, one at a time, in the order
 * they were asked.
 */
internal class AndroidHostNotices(
    private val context: Context,
    private val credentials: () -> CredentialStore = { androidCredentialStore(context) },
    private val schedule: NoticeScheduling = NoticeSchedule,
    private val sequence: Executor = Executors.newSingleThreadExecutor(),
) : HostNotices {
    override fun signedIn(origin: String) {
        sequence.execute {
            synchronized(NoticeFilesLock) {
                val home = noticeHomeFile(context)
                if (home.read()?.origin != origin) toldFiles(context).clear()
                home.write(origin)
            }
            schedule.start(context)
        }
    }

    override fun keptHome(): String? {
        val address = noticeHomeFile(context).read() ?: return null
        // A sign-in that cannot be read now (a locked phone) is not a sign-in that is gone: the files stay.
        val credential = try { credentials().read(address) } catch (_: Exception) { return null }
        if (credential == null) { signedOut(); return null }
        return address.origin
    }

    override fun signedOut() {
        sequence.execute {
            schedule.stop(context)
            synchronized(NoticeFilesLock) {
                noticeHomeFile(context).clear()
                toldFiles(context).clear()
                alwaysOnFile(context).set(false)
            }
        }
    }
}
