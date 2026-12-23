package agency.android.app.notices

import agency.android.app.MainActivity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent

private const val CHANNEL = "notices"

/** Posts notices as notifications of the system. A tap opens what the notice is of; the same notice again replaces its notification. */
internal class NoticePoster(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val words = NoticeWords.forLanguage(context.resources.configuration.locales[0].language)

    /** False when the person has turned the app's notifications off or has not allowed them: nothing would be shown, so nothing is read. */
    fun isAllowed(): Boolean = manager.areNotificationsEnabled()

    fun post(notices: List<Notice>) {
        if (notices.isEmpty()) return
        manager.createNotificationChannel(NotificationChannel(CHANNEL, words.channelName, NotificationManager.IMPORTANCE_DEFAULT))
        notices.forEach { notice ->
            // Intents that differ only by their extras are the same one to the system, so each notice has the request code of its own tag; otherwise every tap would open the last notice.
            val open = PendingIntent.getActivity(
                context, notice.tag.hashCode(), Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP).withTarget(notice.target),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            val built = Notification.Builder(context, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_notify_chat)
                .setContentTitle(words.title(notice))
                .setContentText(words.body(notice))
                .setContentIntent(open)
                .setAutoCancel(true)
                .build()
            manager.notify(notice.tag, 0, built)
        }
    }
}
