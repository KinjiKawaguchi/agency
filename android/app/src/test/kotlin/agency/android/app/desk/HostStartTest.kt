package agency.android.app.desk

import agency.android.app.FakeKeys
import agency.android.app.FakeNode
import agency.android.app.admission.Admission
import agency.android.app.admission.AdmissionUnavailable
import agency.android.app.enrollment.AccountChanged
import agency.android.app.enrollment.Enrollment
import agency.android.app.notices.FakeHostNotices
import agency.android.app.notices.NoticeTarget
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

private const val HOME = "https://example.test"

/** What the model does when the app is opened: it connects to the home it keeps, with what is kept for it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class HostStartTest {
    private val notices = FakeHostNotices(HOME)
    private val node = FakeNode()
    private fun settle() = shadowOf(Looper.getMainLooper()).idle()
    private fun model() = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main, notices = notices)
    private fun opened(): HostModel = model().also { it.opened(); settle() }

    @Test fun openingTheAppConnectsToTheKeptHome() {
        val model = opened()
        assertEquals(HOME, model.state.value.address)
        assertNull(model.state.value.keptAddress)
    }

    @Test fun withNoKeptHomeTheConnectionScreenIsEmptyAndNothingIsRead() {
        notices.home = null
        val model = opened()
        assertNull(model.state.value.address)
        assertNull(model.state.value.keptAddress)
        assertFalse(model.state.value.busy)
        assertEquals(0, node.reads)
    }

    @Test fun aKeptSignInThatIsRefusedLandsOnTheConnectionScreenWithTheAddress() {
        mapOf(AdmissionUnavailable() to HostProblem.SIGN_IN, AccountChanged() to HostProblem.ACCOUNT_CHANGED).forEach { (error, problem) ->
            notices.events.clear()
            node.onInbox = { throw error }
            val model = opened()
            assertNull(model.state.value.address)
            assertEquals(problem, model.state.value.problem)
            assertEquals(HOME, model.state.value.keptAddress)
            assertTrue("$problem", "out" in notices.events)
        }
    }

    @Test fun aHomeThatCannotBeReachedKeepsTheNoticesAndShowsItsAddress() {
        node.onInbox = { throw IllegalStateException("offline") }
        val model = opened()
        assertNull(model.state.value.address)
        assertEquals(HOME, model.state.value.keptAddress)
        assertFalse("out" in notices.events)
    }

    @Test fun openingTheScreenAgainConnectsNoMore() {
        node.onInbox = { throw IllegalStateException("offline") }
        val model = opened()
        notices.events.clear()
        model.opened()
        settle()
        assertFalse("kept" in notices.events)
    }

    @Test fun aNoticeTappedToOpenTheAppConnectsOnceAndKeepsTheTap() {
        val model = model()
        model.noticeTapped(NoticeTarget.Devices)
        model.opened()
        settle()
        assertEquals(HOME, model.state.value.address)
        assertEquals(NoticeTarget.Devices, model.noticeTarget.value)
        assertEquals(1, notices.events.count { it == "kept" })
    }

    @Test fun aNoticeTappedAfterAnOpeningThatCouldNotReachTheHomeConnectsOnceItCan() {
        node.onInbox = { throw IllegalStateException("offline") }
        val model = opened()
        assertNull(model.state.value.address)
        node.onInbox = null
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertEquals(HOME, model.state.value.address)
        assertEquals(NoticeTarget.Devices, model.noticeTarget.value)
    }

    @Test fun aNoticeTapDoesNotReplaceAHomeThePersonAskedForAndCouldNotReach() {
        node.onInbox = { throw IllegalStateException("offline") }
        val model = model()
        model.connect("https://other.example")
        settle()
        node.onInbox = null
        model.noticeTapped(NoticeTarget.Devices)
        settle()
        assertNull(model.state.value.address)
        assertNull(model.noticeTarget.value)
    }

    @Test fun aConnectionThePersonBeginsWhileTheKeptHomeIsReadIsTheirs() {
        val model = model()
        notices.onKeptHome = { model.connect("https://other.example") }
        model.opened()
        settle()
        assertEquals("https://other.example", model.state.value.address)
        assertNull(model.state.value.keptAddress)
    }
}
