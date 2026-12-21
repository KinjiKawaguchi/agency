package agency.android.app.notices

import android.content.Context
import java.util.concurrent.Executor
import java.util.concurrent.Executors

/** What the host does about the notices when a sign-in is made and when it ends. */
internal interface HostNotices {
    fun signedIn(origin: String)
    fun signedOut()
}

/**
 * Keeps the home's origin, and what was told, for as long as the sign-in lasts, and runs the job. The files are written off the main thread, one at a time, in the order
 * they were asked.
 */
internal class AndroidHostNotices(
    private val context: Context,
    private val schedule: NoticeScheduling = NoticeSchedule,
    private val sequence: Executor = Executors.newSingleThreadExecutor(),
) : HostNotices {
    override fun signedIn(origin: String) {
        sequence.execute {
            val home = noticeHomeFile(context)
            if (home.read()?.origin != origin) toldFiles(context).clear()
            home.write(origin)
            schedule.start(context)
        }
    }

    override fun signedOut() {
        sequence.execute {
            schedule.stop(context)
            noticeHomeFile(context).clear()
            toldFiles(context).clear()
        }
    }
}
