package agency.android.app.enrollment

import agency.android.app.R
import agency.android.app.desk.EnrollmentRead
import agency.android.app.desk.HostProblem
import agency.android.app.desk.hostReadFailure
import agency.android.client.inbox.Org
import agency.android.client.pairing.PairingStatus
import agency.android.client.reading.Reading
import agency.android.inbox.InboxTheme
import android.content.Context
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.test.core.app.ApplicationProvider
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PairingCardTest {
    @get:Rule val compose = createComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val orgs = listOf(Org("acme", "Acme", emptyList()))

    @Test fun `only an answered pairing offers to add the device`() {
        var read by mutableStateOf<EnrollmentRead?>(null)
        compose.setContent { InboxTheme { PairingCard(read, orgs, "acme", false, {}, {}, {}) } }
        compose.onNodeWithTag("pairing-card").assertDoesNotExist()

        compose.runOnIdle { read = Reading.Loading }
        compose.onNodeWithText(context.getString(R.string.pairing_checking)).assertExists()
        compose.onNodeWithTag("add-device").assertDoesNotExist()

        compose.runOnIdle { read = hostReadFailure(HostProblem.HARDWARE) }
        compose.onNodeWithText(context.getString(R.string.problem_hardware)).assertExists()
        compose.onNodeWithText(context.getString(R.string.read_again)).assertIsEnabled()
        compose.onNodeWithTag("add-device").assertDoesNotExist()

        compose.runOnIdle { read = Reading.Complete(PairingStatus.NotRequested) }
        compose.onNodeWithTag("add-device").assertIsEnabled()
        compose.onNodeWithText(context.getString(R.string.pairing_checking)).assertDoesNotExist()
    }
}
