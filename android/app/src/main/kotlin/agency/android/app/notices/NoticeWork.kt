package agency.android.app.notices

import agency.android.app.BuildConfig
import agency.android.app.admission.ClientHomeNode
import agency.android.app.admission.HomeNode
import agency.android.app.admission.credentials.CredentialStore
import agency.android.app.admission.credentials.androidCredentialStore
import agency.android.client.node.AppRelease
import agency.android.client.node.NodeAddress
import agency.android.client.node.NodeClient
import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.io.File
import java.util.concurrent.TimeUnit

private const val WORK_NAME = "notices"

/** The shortest period Android lets a periodic job have. A sleeping phone runs it later. */
internal const val NOTICE_PERIOD_MINUTES = 15L

/** The private, backup-excluded place of the two files of the notices and of what they need: the same directory the sign-in is kept under, in its own folder. */
internal fun noticeFolder(context: Context) = File(context.noBackupFilesDir, "notices")

internal fun noticeHomeFile(context: Context) = NoticeHomeFile(File(noticeFolder(context), "home"))
internal fun toldFiles(context: Context) = ToldFiles(File(noticeFolder(context), "told.json"))
internal fun noticeKindsFile(context: Context) = NoticeKindsFile(File(noticeFolder(context), "kinds"))

/** A run over this device's own files, the kinds turned off among them; how it reaches the node and how it posts are given. */
internal fun noticeRun(context: Context, credentials: CredentialStore, node: (NodeAddress, String) -> HomeNode, post: (List<Notice>) -> Unit) =
    NoticeRun(noticeHomeFile(context), credentials, toldFiles(context), node, post, noticeKindsFile(context)::on)

/** One run as the periodic job and the always-connected mode make it. It tells nothing, and reads nothing, unless the app's notifications are allowed. */
internal fun runNotices(context: Context, credentials: CredentialStore = androidCredentialStore(context)): NoticeRunResult {
    val poster = NoticePoster(context)
    if (!poster.isAllowed()) return NoticeRunResult.Stopped
    val release = AppRelease(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE.toString())
    return noticeRun(context, credentials, { address, token -> ClientHomeNode(NodeClient.admitted(address, release, token)) }, poster::post).run()
}

/** What runs while the app is closed. */
class NoticeWorker(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
    override fun doWork(): Result {
        runNotices(applicationContext)
        return Result.success()
    }
}

/** What runs the job, so that the host's keeping of the files can be tried without a scheduler. */
internal interface NoticeScheduling {
    fun start(context: Context)
    fun stop(context: Context)
}

/** The job is scheduled after a sign-in and cancelled with it, under one name so that it is never twice. The always-connected mode, when on, starts and stops with it. */
internal object NoticeSchedule : NoticeScheduling {
    override fun start(context: Context) {
        val request = PeriodicWorkRequestBuilder<NoticeWorker>(NOTICE_PERIOD_MINUTES, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(WORK_NAME, ExistingPeriodicWorkPolicy.KEEP, request)
        if (alwaysOnFile(context).isOn()) AlwaysOnService.start(context)
    }

    override fun stop(context: Context) {
        WorkManager.getInstance(context).cancelUniqueWork(WORK_NAME)
        AlwaysOnService.stop(context)
    }
}
