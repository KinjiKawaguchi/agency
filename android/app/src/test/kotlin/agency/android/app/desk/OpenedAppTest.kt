package agency.android.app.desk

import agency.android.app.AgencyApplication
import agency.android.app.FakeNode
import agency.android.app.MainActivity
import agency.android.app.R
import agency.android.app.admission.Admission
import agency.android.app.admission.AdmissionUnavailable
import agency.android.app.notices.FakeHostNotices
import android.os.Looper
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

private const val HOME = "https://example.test"

/** The activity itself, opened from the launcher by an app that keeps a home. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = KeptHomeApplication::class, qualifiers = "en-w390dp-h844dp")
class OpenedAppTest {
    @get:Rule val compose = createAndroidComposeRule<MainActivity>()

    @Test fun theLauncherConnectsToTheKeptHome() {
        val model = (compose.activity.application as AgencyApplication).hostModel
        compose.waitUntil(5_000) { shadowOf(Looper.getMainLooper()).idle(); model.state.value.address == HOME }
        compose.onNodeWithText(compose.activity.getString(R.string.change_node)).assertIsDisplayed()
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = RefusedHomeApplication::class, qualifiers = "en-w390dp-h844dp")
class OpenedAppRefusedTest {
    @get:Rule val compose = createAndroidComposeRule<MainActivity>()

    @Test fun aRefusedSignInShowsTheConnectionScreenWithTheAddressFilledIn() {
        val model = (compose.activity.application as AgencyApplication).hostModel
        compose.waitUntil(5_000) { shadowOf(Looper.getMainLooper()).idle(); model.state.value.problem == HostProblem.SIGN_IN }
        compose.onNodeWithTag("home-address").assertTextContains(HOME)
    }
}

class KeptHomeApplication : AgencyApplication() {
    internal override val admission = Admission { FakeNode() }
    internal override val notices = FakeHostNotices(HOME)
}

class RefusedHomeApplication : AgencyApplication() {
    internal override val admission = Admission { throw AdmissionUnavailable() }
    internal override val notices = FakeHostNotices(HOME)
}
