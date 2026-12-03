package agency.android.app.desk

import agency.android.inbox.InboxTheme
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.*
import org.junit.Test
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-rUS-w390dp-h844dp")
class RootTimeCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @Test fun unknownTimes() {
        val at = mutableStateOf("")
        compose.setContent { InboxTheme { RootChangeScreen(entry(at.value), {}) } }
        for (value in listOf("", "x", "2026-13-45T25:00:00Z")) {
            compose.runOnIdle { at.value = value }
            compose.onNodeWithText("Time not known").assertExists()
            if (value.isNotEmpty()) compose.onAllNodes(hasText(value, true)).assertCountEquals(0)
        }
    }
    @Test fun knownTime() {
        val at = "2026-12-01T12:00:00Z"
        compose.setContent { InboxTheme { RootChangeScreen(entry(at), {}) } }
        val expected = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(Locale.US)
            .withZone(ZoneId.systemDefault()).format(Instant.parse(at))
        compose.onNodeWithText(expected).assertExists()
        compose.onNodeWithText(at).assertDoesNotExist()
    }
    private fun entry(at: String) = agency.android.inbox.InboxEntry("one", agency.android.client.inbox.InboxGroup.SIGNATURES,
        "acme", null, "Acme", null, "Change", null, at, null, 0)
}
