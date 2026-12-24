package agency.android.app.notices

import agency.android.app.snapshot
import agency.android.client.reading.Reading
import agency.android.client.talk.ConversationKey
import agency.android.inbox.entries
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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

    @Test fun aRequestThatIsNoLongerShownIsSaidToBeMissing() {
        val gone = request.copy(request = "gone")
        assertEquals(NoticeOpening.Missing(gone), noticeOpening(gone, entries, canTalk = false, isReading = false))
        assertEquals(NoticeOpening.Missing(request), noticeOpening(request, null, canTalk = false, isReading = false))
    }

    @Test fun aRequestMissingAfterEveryTeamWasReadIsSaidToBeGone() {
        val gone = request.copy(request = "gone")
        assertEquals("detail.missing", missingRequestKey(gone, Reading.Complete(snapshot())))
        assertNull(missingRequestKey(request, Reading.Complete(snapshot())))
        assertNull(missingRequestKey(null, Reading.Complete(snapshot())))
        assertNull(missingRequestKey(gone, Reading.Loading))
    }

    @Test fun aRequestMissingAfterAReadThatFellShortMayBeInWhatWasNotRead() {
        val gone = request.copy(request = "gone")
        assertEquals("detail.missingUnread", missingRequestKey(gone, Reading.Partial(snapshot(), emptyList())))
        assertEquals("detail.missingUnread", missingRequestKey(gone, Reading.Complete(snapshot(), refreshFailed = "503")))
        assertEquals("detail.missingUnread", missingRequestKey(gone, Reading.Unreadable(emptyList())))
    }

    @Test fun aRequestOfAnotherTeamWithTheSameIdIsNotTheOne() {
        listOf(request.copy(team = "other"), request.copy(org = "other")).forEach {
            assertEquals(NoticeOpening.Missing(it), noticeOpening(it, entries, canTalk = false, isReading = false))
        }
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
