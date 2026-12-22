package agency.android.app.desk

import agency.android.app.FakeKeys
import agency.android.app.FakeNode
import agency.android.app.admission.Admission
import agency.android.app.enrollment.Enrollment
import agency.android.app.notices.NoticeTarget
import android.os.Looper
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** What the model keeps of a tap on a notice, with no screen to answer it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class HostNoticeTargetTest {
    private fun settle() = shadowOf(Looper.getMainLooper()).idle()
    private fun model() = HostModel(Admission { FakeNode() }, Enrollment(FakeKeys()), Dispatchers.Main)

    @Test fun aTapIsKeptWhileAHomeIsConnectedUntilTheScreenAnswersIt() {
        val model = model()
        model.connect("https://example.test")
        settle()
        model.noticeTapped(NoticeTarget.Devices)
        assertEquals(NoticeTarget.Devices, model.noticeTarget.value)
        model.noticeOpened()
        assertNull(model.noticeTarget.value)
    }

    @Test fun aTapBeforeAnyHomeIsConnectedIsNotKept() {
        val model = model()
        model.noticeTapped(NoticeTarget.Devices)
        assertNull(model.noticeTarget.value)
    }

    @Test fun aDisconnectDropsATapThatWasNotAnsweredYet() {
        val model = model()
        model.connect("https://example.test")
        settle()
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
}
