package agency.android.app.notices

import agency.android.app.MainActivity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** How long the always-connected mode waits after one read before the next: what the web client waits. */
internal const val ALWAYS_ON_PERIOD_SECONDS = 30L

private const val STANDING_CHANNEL = "always"
private const val STANDING_ID = 1

private fun everyOnAThread(seconds: Long, action: () -> Unit): AutoCloseable {
    val thread = Executors.newSingleThreadScheduledExecutor()
    thread.scheduleWithFixedDelay(action, 0, seconds, TimeUnit.SECONDS)
    return AutoCloseable { thread.shutdownNow() }
}

/**
 * The always-connected mode: while it is on, the same run as the periodic job, every [ALWAYS_ON_PERIOD_SECONDS], with the standing notification Android asks of a service
 * that runs while the app is closed. It holds no wake lock, so a sleeping phone reads later, and it keeps no sign-in: each run reads the kept one, which a locked phone
 * cannot.
 */
class AlwaysOnService : Service() {
    private var reads: AutoCloseable? = null
    internal var every: (Long, () -> Unit) -> AutoCloseable = ::everyOnAThread
    internal var read: (Context) -> Unit = ::runNotices

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Android ends the app when a service started for the foreground does not show its notification, so it is shown before anything is decided.
        showStanding()
        if (!isAlwaysOnWanted(this)) {
            stopSelf()
            return START_NOT_STICKY
        }
        // A run that throws would end the schedule, and the standing notification would say the app is connected when nothing reads.
        if (reads == null) reads = every(ALWAYS_ON_PERIOD_SECONDS) { runCatching { read(applicationContext) } }
        return START_STICKY
    }

    override fun onDestroy() {
        reads?.close()
        reads = null
    }

    private fun showStanding() {
        val words = NoticeWords.forLanguage(resources.configuration.locales[0].language)
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(STANDING_CHANNEL, words.alwaysChannelName, NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(
            this, STANDING_CHANNEL.hashCode(), Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val standing = Notification.Builder(this, STANDING_CHANNEL)
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle(words.alwaysTitle)
            .setContentIntent(open)
            .setOngoing(true)
            .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) startForeground(STANDING_ID, standing, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        else startForeground(STANDING_ID, standing)
    }

    internal companion object {
        /** Starts the service. Android refuses it to an app in the background; it is then started the next time the app connects. */
        fun start(context: Context) {
            try {
                context.startForegroundService(Intent(context, AlwaysOnService::class.java))
            } catch (_: IllegalStateException) {
                return
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, AlwaysOnService::class.java))
        }
    }
}

/** Brings the mode back after the phone restarts or the app is updated, which end the service. */
class AlwaysOnReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val isRestart = intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED
        if (isRestart && isAlwaysOnWanted(context)) AlwaysOnService.start(context)
    }
}
