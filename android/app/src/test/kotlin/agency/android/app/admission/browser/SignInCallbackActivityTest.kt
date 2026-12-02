package agency.android.app.admission.browser

import agency.android.app.AgencyApplication
import agency.android.app.admission.*
import agency.android.client.node.NodeAddress
import android.content.Intent
import android.net.Uri
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = CallbackTestApplication::class)
class SignInCallbackActivityTest {
    @Test fun acceptedCallbackReturnsToTheHostAndFinishesWithoutAVisibleScreen() {
        val app = RuntimeEnvironment.getApplication() as CallbackTestApplication
        app.accept = true
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse("https://example.test/app/callback#fixture"))
        val activity = Robolectric.buildActivity(SignInCallbackActivity::class.java, intent).create().get()
        assertTrue(activity.isFinishing)
        assertEquals(1, app.deliveries)
        val returned = shadowOf(activity).nextStartedActivity
        assertEquals("agency.android.app.MainActivity", returned.component!!.className)
        assertEquals(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP, returned.flags)
    }

    @Test fun rejectedExplicitIntentDoesNotOpenTheHost() {
        val app = RuntimeEnvironment.getApplication() as CallbackTestApplication
        app.accept = true
        val intent = Intent(Intent.ACTION_SEND, Uri.parse("https://example.test/app/callback#unrelated"))
            .setClass(app, SignInCallbackActivity::class.java)
        val activity = Robolectric.buildActivity(SignInCallbackActivity::class.java, intent).create().get()
        assertTrue(activity.isFinishing)
        assertEquals(0, app.deliveries)
        assertNull(shadowOf(activity).nextStartedActivity)
    }
}

class CallbackTestApplication : AgencyApplication() {
    var accept = false
    var deliveries = 0
    internal override val admission: Admission = object : Admission {
        override suspend fun open(address: NodeAddress): HomeNode = throw AdmissionUnavailable()
        override fun acceptCallback(intent: Intent): Boolean { deliveries++; return accept }
    }
}
