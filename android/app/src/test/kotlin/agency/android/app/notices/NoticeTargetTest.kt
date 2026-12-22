package agency.android.app.notices

import android.content.Intent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A tap carries its target in the extras of an intent, and an intent that names none of them opens nothing. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class NoticeTargetTest {
    private val targets = listOf(
        NoticeTarget.Conversation("acme", "app", "coder"),
        NoticeTarget.Request("acme", "app", "r-1"),
        NoticeTarget.Devices,
        NoticeTarget.HeldChanges,
        NoticeTarget.Inbox,
    )

    @Test fun eachTargetComesBackFromItsIntent() {
        targets.forEach { assertEquals(it, Intent().withTarget(it).noticeTarget()) }
    }

    @Test fun aPartThatContainsTheSeparatorOfAKeyStaysWhole() {
        val target = NoticeTarget.Request("a/b", "c:d", "e f/g")
        assertEquals(target, Intent().withTarget(target).noticeTarget())
    }

    @Test fun anIntentWithoutATargetOrWithAnUnknownKindOrAMissingPartOpensNothing() {
        assertNull(Intent().noticeTarget())
        assertNull(Intent().putExtra("notice-kind", "elsewhere").noticeTarget())
        assertNull(Intent().putExtra("notice-kind", "request").putExtra("notice-org", "acme").putExtra("notice-team", "app").noticeTarget())
        assertNull(Intent().putExtra("notice-kind", "conversation").putExtra("notice-org", "acme").putExtra("notice-team", "").putExtra("notice-id", "coder").noticeTarget())
    }

    @Test fun anActivityStartedAgainFromItsSavedStateIsNotATapAgain() {
        val intent = Intent().withTarget(NoticeTarget.Devices)
        assertEquals(NoticeTarget.Devices, intent.launchedNoticeTarget(isRestored = false))
        assertNull(intent.launchedNoticeTarget(isRestored = true))
    }
}
