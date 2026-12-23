package agency.android.app.notices

import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.app.Service
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import androidx.work.Configuration
import androidx.work.WorkManager
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The always-connected mode: off until switched on, the standing notification while it runs, a read every half minute, and back after a restart. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja")
class AlwaysOnTest {
    private val context: Application = RuntimeEnvironment.getApplication()
    private val periods = mutableListOf<Long>()
    private val scheduled = mutableListOf<() -> Unit>()
    private var closed = 0
    private var reads = 0

    private fun service(): AlwaysOnService = Robolectric.buildService(AlwaysOnService::class.java).create().get().also {
        it.every = { seconds, action -> periods += seconds; scheduled += action; AutoCloseable { closed++ } }
        it.read = { _, _ -> reads++; NoticeRunResult.Stopped }
    }

    private fun AlwaysOnService.begin() = onStartCommand(Intent(context, AlwaysOnService::class.java), 0, 1)

    private fun switchOn() {
        alwaysOnFile(context).set(true)
        noticeHomeFile(context).write("https://node.example")
    }

    private fun started(): ComponentName? = shadowOf(context).nextStartedService?.component

    @Test fun itIsOffUntilSwitchedOnAndNeedsAHomeToRead() {
        assertFalse(alwaysOnFile(context).isOn())
        alwaysOnFile(context).set(true)
        assertTrue(alwaysOnFile(context).isOn())
        assertFalse("there is no home to read", isAlwaysOnWanted(context))
        noticeHomeFile(context).write("https://node.example")
        assertTrue(isAlwaysOnWanted(context))
        alwaysOnFile(context).set(false)
        assertFalse(isAlwaysOnWanted(context))
    }

    @Test fun whileWantedItShowsItsStandingNotificationAndReadsEveryHalfMinuteOnce() {
        switchOn()
        val service = service()
        assertEquals(Service.START_STICKY, service.begin())
        val standing = shadowOf(service).lastForegroundNotification
        assertEquals("常時接続中です", standing.extras.getCharSequence(Notification.EXTRA_TITLE).toString())
        assertTrue(standing.flags and Notification.FLAG_ONGOING_EVENT != 0)
        assertNotNull("a tap opens the app", standing.contentIntent)
        val channel = context.getSystemService(NotificationManager::class.java).getNotificationChannel(standing.channelId)
        assertEquals("常時接続", channel.name.toString())
        assertEquals(NotificationManager.IMPORTANCE_LOW, channel.importance)
        assertEquals(listOf(30L), periods)
        scheduled.single()()
        scheduled.single()()
        assertEquals(2, reads)
        service.begin()
        assertEquals("a second start schedules nothing more", listOf(30L), periods)
        service.onDestroy()
        assertEquals(1, closed)
    }

    @Test fun aReadThatThrowsDoesNotEndTheSchedule() {
        switchOn()
        val service = service()
        service.read = { _, _ -> error("unreadable") }
        service.begin()
        scheduled.single()()
    }

    @Test fun notWantedItShowsTheNotificationAndTellsItselfToStop() {
        val service = service()
        assertEquals(Service.START_NOT_STICKY, service.begin())
        assertNotNull(shadowOf(service).lastForegroundNotification)
        assertTrue(shadowOf(service).isStoppedBySelf)
        assertTrue(periods.isEmpty())
    }

    @Test fun itsOwnScheduleReadsAtOnce() {
        switchOn()
        val service = Robolectric.buildService(AlwaysOnService::class.java).create().get()
        val read = CountDownLatch(1)
        service.read = { _, _ -> read.countDown(); NoticeRunResult.Stopped }
        service.begin()
        assertTrue(read.await(5, TimeUnit.SECONDS))
        service.onDestroy()
    }

    @Test fun aRestartOfThePhoneOrAnUpdateBringsItBackOnlyWhenWanted() {
        val receiver = AlwaysOnReceiver()
        receiver.onReceive(context, Intent(Intent.ACTION_BOOT_COMPLETED))
        assertNull(started())
        switchOn()
        receiver.onReceive(context, Intent(Intent.ACTION_POWER_CONNECTED))
        assertNull(started())
        receiver.onReceive(context, Intent(Intent.ACTION_BOOT_COMPLETED))
        assertEquals(AlwaysOnService::class.java.name, started()?.className)
        receiver.onReceive(context, Intent(Intent.ACTION_MY_PACKAGE_REPLACED))
        assertEquals(AlwaysOnService::class.java.name, started()?.className)
    }

    @Test fun theScheduleOfASignInStartsTheModeWhenItIsOnAndADisconnectStopsIt() {
        WorkManager.initialize(context, Configuration.Builder().build())
        NoticeSchedule.start(context)
        assertNull(started())
        alwaysOnFile(context).set(true)
        NoticeSchedule.start(context)
        assertEquals(AlwaysOnService::class.java.name, started()?.className)
        NoticeSchedule.stop(context)
        assertEquals(AlwaysOnService::class.java.name, shadowOf(context).nextStoppedService?.component?.className)
    }

    @Test fun theAppDeclaresTheServiceForASpecialUseAndTheReceiverForRestarts() {
        val packages = context.packageManager
        val service = ComponentName(context, AlwaysOnService::class.java)
        val info = packages.getServiceInfo(service, 0)
        assertFalse(info.exported)
        assertEquals(ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE, info.foregroundServiceType)
        for (action in listOf(Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED)) {
            val names = packages.queryBroadcastReceivers(Intent(action).setPackage(context.packageName), 0).map { it.activityInfo.name }
            assertTrue(action, AlwaysOnReceiver::class.java.name in names)
        }
        val asked = packages.getPackageInfo(context.packageName, PackageManager.GET_PERMISSIONS).requestedPermissions.orEmpty().toList()
        assertTrue(asked.containsAll(listOf("android.permission.FOREGROUND_SERVICE", "android.permission.FOREGROUND_SERVICE_SPECIAL_USE", "android.permission.RECEIVE_BOOT_COMPLETED")))
    }
}
