package agency.android.app.desk

import agency.android.app.FakeKeys
import agency.android.app.FakeNode
import agency.android.app.admission.Admission
import agency.android.app.admission.AdmissionUnavailable
import agency.android.app.admission.credentials.CredentialUnavailable
import agency.android.app.enrollment.AccountChanged
import agency.android.app.enrollment.Enrollment
import agency.android.app.notices.FakeHostNotices
import agency.android.app.notices.NoticeTarget
import agency.android.app.snapshot
import android.os.Looper
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** What the model keeps of a tap on a notice, and what it does of its own for one, with no screen to answer it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class HostNoticeTargetTest {
    private val notices = FakeHostNotices()
    private val node = FakeNode()
    private fun settle() = shadowOf(Looper.getMainLooper()).idle()
    private fun model() = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main, notices = notices)
    private fun connected(): HostModel = model().also { it.connect("https://example.test"); settle() }

    @Test fun aTapIsKeptWhileAHomeIsConnectedUntilTheScreenAnswersIt() {
        val model = connected()
        model.noticeTapped(NoticeTarget.Devices)
        assertEquals(NoticeTarget.Devices, model.noticeTarget.value)
        model.noticeOpened()
        assertNull(model.noticeTarget.value)
    }

    @Test fun aTapWithAHomeConnectedAsksNoOneForAHome() {
        val model = connected()
        notices.events.clear()
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertFalse("kept" in notices.events)
    }

    private fun readsOnTap(target: NoticeTarget): Int {
        val model = connected()
        val before = node.reads
        model.noticeTapped(target)
        settle()
        return node.reads - before
    }

    @Test fun aTapOnARequestTheInboxDoesNotHoldReadsTheInboxAgain() {
        assertEquals(1, readsOnTap(NoticeTarget.Request("acme", "app", "gone")))
    }

    @Test fun aTapOnARequestTheInboxHoldsReadsNothing() {
        val key = snapshot().requests.first().key
        assertEquals(0, readsOnTap(NoticeTarget.Request(key.org, key.team, key.request)))
    }

    @Test fun theMissingRequestIsKeptUntilThePersonGoesBack() {
        val model = connected()
        val gone = NoticeTarget.Request("acme", "app", "gone")
        model.showMissing(gone)
        assertEquals(gone, model.state.value.namedMissing)
        model.back()
        assertNull(model.state.value.namedMissing)
        // A tap on a change held for a signature asks for that list, which says nothing of the request.
        model.showMissing(gone)
        model.showHeldChanges()
        assertNull(model.state.value.namedMissing)
    }

    @Test fun aDisconnectDropsATapThatWasNotAnsweredYet() {
        val model = connected()
        model.noticeTapped(NoticeTarget.Devices)
        model.disconnect()
        settle()
        assertNull(model.noticeTarget.value)
    }

    @Test fun aTapWhileAHomeIsBeingConnectedIsKept() {
        val model = model()
        model.connect("https://example.test")
        model.noticeTapped(NoticeTarget.Devices)
        assertEquals(NoticeTarget.Devices, model.noticeTarget.value)
    }

    @Test fun aTapWithNoHomeConnectsToTheKeptHomeAndKeepsTheTapForTheScreen() {
        notices.home = "https://example.test"
        val model = model()
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertEquals("https://example.test", model.state.value.address)
        assertEquals(NoticeTarget.Devices, model.noticeTarget.value)
    }

    @Test fun aTapWithNoKeptHomeConnectsToNothingAndIsDropped() {
        val model = model()
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertNull(model.state.value.address)
        assertFalse(model.state.value.busy)
        assertNull(model.noticeTarget.value)
        assertEquals(0, node.reads)
    }

    @Test fun aTapWithNoNoticesWiredIsDropped() {
        val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertNull(model.state.value.address)
        assertNull(model.noticeTarget.value)
    }

    private fun tapFailingWith(error: Exception): HostModel {
        notices.home = "https://example.test"
        node.onInbox = { throw error }
        val model = model()
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        return model
    }

    @Test fun aKeptSignInThatIsOfNoUseAnyMoreEndsTheNoticesAndLeavesThePersonAtTheConnection() {
        mapOf(
            AdmissionUnavailable() to HostProblem.SIGN_IN,
            CredentialUnavailable() to HostProblem.KEPT_SIGN_IN,
            AccountChanged() to HostProblem.ACCOUNT_CHANGED,
        ).forEach { (error, problem) ->
            notices.events.clear()
            val model = tapFailingWith(error)
            assertNull(model.state.value.address)
            assertEquals(problem, model.state.value.problem)
            assertNull(model.noticeTarget.value)
            assertTrue("$problem", "out" in notices.events)
        }
    }

    @Test fun aHomeThatCannotBeReachedForNowKeepsTheNotices() {
        notices.home = "https://example.test"
        node.onInbox = { throw IllegalStateException("offline") }
        val model = model()
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertNull(model.state.value.address)
        assertNull(model.noticeTarget.value)
        assertFalse("out" in notices.events)
    }

    @Test fun aConnectionThePersonBeginsWhileTheKeptHomeIsReadIsTheirsAndTheTapIsDropped() {
        notices.home = "https://example.test"
        val model = model()
        notices.onKeptHome = { model.connect("https://other.example") }
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertEquals("https://other.example", model.state.value.address)
        assertNull(model.noticeTarget.value)
    }
}
