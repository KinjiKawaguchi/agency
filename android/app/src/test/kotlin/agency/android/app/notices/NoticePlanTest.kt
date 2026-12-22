package agency.android.app.notices

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NoticePlanTest {
    private fun observed(
        requests: List<ObservedRequest> = emptyList(), devices: List<ObservedDevice>? = emptyList(), replies: List<ObservedReplies>? = emptyList(),
        hides: Boolean = false, account: String = "alice", heldChanges: List<ObservedHeldChange> = emptyList(),
    ) = Observed(account, hides, requests, devices, replies, heldChanges)

    private val request = ObservedRequest(NoticeTarget.Request("acme", "app", "r-1"), "App", "Ship it")
    private val device = ObservedDevice("d-1", "Pixel")
    private val replies = ObservedReplies(NoticeTarget.Conversation("acme", "app", "coder"), "Coder", 1)
    private val heldChange = ObservedHeldChange("acme", "86dde98cf540b29e", "Acme")
    private val nothing = Told("alice", emptySet(), emptySet(), emptyMap(), emptySet())

    @Test fun theFirstReadTellsNothingAndRecordsWhatIsThere() {
        val plan = plan(observed(listOf(request), listOf(device), listOf(replies), heldChanges = listOf(heldChange)), null)
        assertTrue(plan.notices.isEmpty())
        assertEquals(Told("alice", setOf("acme/app/r-1"), setOf("d-1"), mapOf("acme/app/coder" to 1L), setOf("acme/86dde98cf540b29e")), plan.told)
    }

    @Test fun anotherAccountIsAFirstReadToo() {
        val plan = plan(observed(listOf(request), account = "bob"), Told("alice", emptySet(), emptySet(), emptyMap()))
        assertTrue(plan.notices.isEmpty())
        assertEquals("bob", plan.told.account)
    }

    @Test fun aNewRequestIsToldOnceAndNotAgainWhileItWaits() {
        val first = plan(observed(listOf(request)), nothing)
        assertEquals(listOf(Notice.Request("request/acme/app/r-1", "App", "Ship it", NoticeTarget.Request("acme", "app", "r-1"))), first.notices)
        assertTrue(plan(observed(listOf(request)), first.told).notices.isEmpty())
    }

    @Test fun aRequestThatLeftAndCameBackIsToldAgain() {
        val told = plan(observed(listOf(request)), nothing).told
        val gone = plan(observed(emptyList()), told).told
        assertEquals(1, plan(observed(listOf(request)), gone).notices.size)
    }

    @Test fun aNewDeviceIsToldOnceByItsId() {
        val first = plan(observed(devices = listOf(device)), nothing)
        assertEquals(listOf(Notice.Device("device/d-1", "Pixel")), first.notices)
        assertTrue(plan(observed(devices = listOf(device)), first.told).notices.isEmpty())
    }

    @Test fun aNewHeldChangeIsToldOnceAndNotAgainWhileItWaits() {
        val first = plan(observed(heldChanges = listOf(heldChange)), nothing)
        assertEquals(listOf(Notice.HeldChange("root/acme/86dde98cf540b29e", "Acme")), first.notices)
        assertTrue(plan(observed(heldChanges = listOf(heldChange)), first.told).notices.isEmpty())
    }

    @Test fun twoOrgsHeldChangesAreEachTold() {
        val other = heldChange.copy(org = "beta", orgLabel = "Beta")
        val first = plan(observed(heldChanges = listOf(heldChange)), nothing)
        assertEquals(listOf(Notice.HeldChange("root/beta/86dde98cf540b29e", "Beta")), plan(observed(heldChanges = listOf(heldChange, other)), first.told).notices)
    }

    @Test fun aRecordThatSaysNothingOfHeldChangesRecordsTheOnesThereAndTellsTheNextOne() {
        val first = plan(observed(heldChanges = listOf(heldChange)), nothing.copy(heldChanges = null))
        assertTrue(first.notices.isEmpty())
        val next = heldChange.copy(pushId = "0000000000000000")
        assertEquals(listOf("root/acme/0000000000000000"), plan(observed(heldChanges = listOf(heldChange, next)), first.told).notices.map { it.tag })
    }

    @Test fun aReplyIsToldWhenTheUnreadCountPassesWhatWasToldForItsConversation() {
        val told = Told("alice", emptySet(), emptySet(), mapOf("acme/app/coder" to 1L))
        assertTrue(plan(observed(replies = listOf(replies)), told).notices.isEmpty())
        val more = plan(observed(replies = listOf(replies.copy(unread = 2))), told)
        assertEquals(listOf(Notice.Reply("reply/acme/app/coder", "Coder", NoticeTarget.Conversation("acme", "app", "coder"))), more.notices)
        assertEquals(2L, more.told.replies.getValue("acme/app/coder"))
    }

    @Test fun aCountThatFellBecauseAnotherDeviceReadMakesTheNextReplyNew() {
        val told = Told("alice", emptySet(), emptySet(), mapOf("acme/app/coder" to 3L))
        val read = plan(observed(replies = listOf(replies.copy(unread = 0))), told)
        assertTrue(read.notices.isEmpty())
        assertEquals(0L, read.told.replies.getValue("acme/app/coder"))
        assertEquals(1, plan(observed(replies = listOf(replies.copy(unread = 1))), read.told).notices.size)
    }

    @Test fun aConversationNotToldBeforeIsToldFromZero() {
        assertEquals(1, plan(observed(replies = listOf(replies)), nothing).notices.size)
    }

    @Test fun whatTheNodeDidNotGiveKeepsWhatWasToldAndTellsNothing() {
        val told = Told("alice", setOf("acme/app/r-1"), setOf("d-1"), mapOf("acme/app/coder" to 1L))
        val plan = plan(observed(devices = null, replies = null), told)
        assertTrue(plan.notices.isEmpty())
        assertEquals(setOf("d-1"), plan.told.devices)
        assertEquals(mapOf("acme/app/coder" to 1L), plan.told.replies)
    }

    @Test fun aNodeThatHidesTitlesGivesNoLabelAndNoTitle() {
        val told = plan(observed(), nothing).told
        val notices = plan(observed(listOf(request), listOf(device), listOf(replies), hides = true, heldChanges = listOf(heldChange)), told).notices
        assertEquals(
            listOf(
                Notice.Request("request/acme/app/r-1", null, null, NoticeTarget.Request("acme", "app", "r-1")), Notice.Device("device/d-1", null),
                Notice.Reply("reply/acme/app/coder", null, NoticeTarget.Conversation("acme", "app", "coder")),
                Notice.HeldChange("root/acme/86dde98cf540b29e", null),
            ), notices)
    }

    @Test fun whatIsKeptIsBounded() {
        val many = (1..TOLD_LIMIT + 50).map { ObservedRequest(NoticeTarget.Request("acme", "app", "r-$it"), "App", "T") }
        assertEquals(TOLD_LIMIT, plan(observed(many), nothing).told.requests.size)
        val changes = (1..TOLD_LIMIT + 50).map { heldChange.copy(pushId = "$it") }
        assertEquals(TOLD_LIMIT, plan(observed(heldChanges = changes), nothing).told.heldChanges?.size)
    }
}
