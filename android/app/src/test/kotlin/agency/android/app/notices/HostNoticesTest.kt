package agency.android.app.notices

import agency.android.app.FakeKeys
import agency.android.app.FakeNode
import agency.android.app.admission.Admission
import agency.android.app.desk.HostModel
import agency.android.app.enrollment.Enrollment
import android.os.Looper
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The origin of the home, and what was told, live exactly as long as the sign-in the host holds. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class HostNoticesTest {
    private class Recorder : HostNotices {
        val events = mutableListOf<String>()
        override fun signedIn(origin: String) { events += "in $origin" }
        override fun signedOut() { events += "out" }
    }

    private fun settle() = shadowOf(Looper.getMainLooper()).idle()

    @Test fun aSignInIsToldToTheNoticesAndADisconnectEndsThem() {
        val notices = Recorder()
        val model = HostModel(Admission { FakeNode() }, Enrollment(FakeKeys()), Dispatchers.Main, notices = notices)
        model.connect("https://example.test")
        settle()
        assertEquals(listOf("in https://example.test"), notices.events)
        model.disconnect()
        settle()
        assertEquals(listOf("in https://example.test", "out"), notices.events)
    }

    @Test fun aGuestIsNeverToldToTheNotices() {
        val notices = Recorder()
        val guest = FakeNode().apply { snapshot = snapshot.copy(me = snapshot.me.copy(isGuest = true)) }
        val model = HostModel(Admission { guest }, Enrollment(FakeKeys()), Dispatchers.Main, notices = notices)
        model.connect("https://example.test")
        settle()
        assertEquals(emptyList<String>(), notices.events)
        model.disconnect()
        settle()
        assertEquals(listOf("out"), notices.events)
    }

    @Test fun aSignInThatFailsIsNeverToldToTheNotices() {
        val notices = Recorder()
        val failing = FakeNode().apply { onInbox = { throw agency.android.app.admission.AdmissionUnavailable() } }
        val model = HostModel(Admission { failing }, Enrollment(FakeKeys()), Dispatchers.Main, notices = notices)
        model.connect("https://example.test")
        settle()
        assertEquals(emptyList<String>(), notices.events)
    }
}
