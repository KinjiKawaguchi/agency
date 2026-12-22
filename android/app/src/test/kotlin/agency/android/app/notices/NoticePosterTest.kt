package agency.android.app.notices

import android.app.NotificationManager
import android.content.Context
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** A notification carries the target of its notice, and the taps of two notices do not meet in one pending intent. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class NoticePosterTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val manager = shadowOf(context.getSystemService(NotificationManager::class.java))
    private val first = Notice.Request("request/acme/app/r-1", "App", "One", NoticeTarget.Request("acme", "app", "r-1"))
    private val second = Notice.Request("request/acme/app/r-2", "App", "Two", NoticeTarget.Request("acme", "app", "r-2"))
    private val reply = Notice.Reply("reply/acme/app/coder", "Coder", NoticeTarget.Conversation("acme", "app", "coder"))
    private val device = Notice.Device("device/d-1", "Pixel")
    private val heldChange = Notice.HeldChange("root/acme/86dde98cf540b29e", "Acme")

    private val teamNode = Notice.TeamNode("team-node/acme/0123456789abcdef", "App", 1, false)
    private val every = listOf(first, second, reply, device, heldChange, teamNode)

    private fun tapOf(notice: Notice) = shadowOf(manager.getNotification(notice.tag, 0).contentIntent)

    @Test fun aNodeThatAnswersAgainReplacesTheNoticeThatItWasSilent() {
        NoticePoster(context).post(listOf(teamNode))
        NoticePoster(context).post(listOf(teamNode.copy(isBack = true)))
        assertEquals(1, manager.size())
        assertEquals("The node of team App answers again", shadowOf(manager.getNotification(teamNode.tag, 0)).contentTitle)
    }

    @Test fun eachNotificationOpensTheTargetOfItsNotice() {
        NoticePoster(context).post(every)
        every.forEach { assertEquals(it.target, tapOf(it).savedIntent.noticeTarget()) }
    }

    @Test fun twoNotificationsDoNotShareARequestCode() {
        NoticePoster(context).post(every)
        val codes = every.map { tapOf(it).requestCode }
        assertEquals(codes.size, codes.toSet().size)
        assertNotEquals(tapOf(first).requestCode, tapOf(second).requestCode)
    }

    @Test fun aTapStartsTheActivityOnTopOfItsTaskAndNeverTwice() {
        NoticePoster(context).post(listOf(first))
        val intent = tapOf(first).savedIntent
        assertEquals(android.content.Intent.FLAG_ACTIVITY_NEW_TASK or android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP, intent.flags and (android.content.Intent.FLAG_ACTIVITY_NEW_TASK or android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP or android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP))
    }
}
