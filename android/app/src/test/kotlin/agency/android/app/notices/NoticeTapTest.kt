package agency.android.app.notices

import agency.android.app.snapshot
import agency.android.client.talk.ConversationKey
import agency.android.inbox.entries
import org.junit.Assert.assertEquals
import org.junit.Test

/** Where a tapped notice goes, given what the inbox shows now. */
class NoticeTapTest {
    private val entries = snapshot().entries()
    private val key = snapshot().requests.first().key
    private val request = NoticeTarget.Request(key.org, key.team, key.request)

    @Test fun aRequestThatIsShownOpensItsEntry() {
        val opening = noticeOpening(request, entries, canTalk = false, isReading = false)
        assertEquals(entries.first { it.request?.id == key.request }, (opening as NoticeOpening.Request).entry)
    }

    @Test fun aRequestThatIsNoLongerShownOpensNothing() {
        assertEquals(NoticeOpening.Nothing, noticeOpening(request.copy(request = "gone"), entries, canTalk = false, isReading = false))
        assertEquals(NoticeOpening.Nothing, noticeOpening(request, null, canTalk = false, isReading = false))
    }

    @Test fun aRequestOfAnotherTeamWithTheSameIdIsNotTheOne() {
        assertEquals(NoticeOpening.Nothing, noticeOpening(request.copy(team = "other"), entries, canTalk = false, isReading = false))
        assertEquals(NoticeOpening.Nothing, noticeOpening(request.copy(org = "other"), entries, canTalk = false, isReading = false))
    }

    @Test fun aConversationOpensOnlyWhereTalkingIsOffered() {
        val target = NoticeTarget.Conversation("acme", "app", "coder")
        assertEquals(NoticeOpening.Conversation(ConversationKey("acme", "app", "coder")), noticeOpening(target, entries, canTalk = true, isReading = false))
        assertEquals(NoticeOpening.Nothing, noticeOpening(target, entries, canTalk = false, isReading = false))
    }

    @Test fun theDevicesOpenWhetherOrNotTheInboxWasRead() {
        assertEquals(NoticeOpening.Devices, noticeOpening(NoticeTarget.Devices, null, canTalk = false, isReading = false))
    }

    @Test fun theListOfHeldChangesOpensWhetherOrNotTheInboxWasRead() {
        assertEquals(NoticeOpening.HeldChanges, noticeOpening(NoticeTarget.HeldChanges, null, canTalk = false, isReading = false))
    }

    @Test fun nothingIsDecidedWhileTheHostIsStillReading() {
        listOf(request, NoticeTarget.Conversation("acme", "app", "coder"), NoticeTarget.Devices, NoticeTarget.HeldChanges).forEach {
            assertEquals(NoticeOpening.Wait, noticeOpening(it, entries, canTalk = true, isReading = true))
        }
    }
}
