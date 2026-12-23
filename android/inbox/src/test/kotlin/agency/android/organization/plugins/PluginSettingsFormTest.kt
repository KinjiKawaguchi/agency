package agency.android.organization.plugins

import agency.android.client.organization.plugins.*
import agency.android.inbox.InboxTheme
import agency.android.organization.OrganizationWords
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What a limit typed in the settings sheet comes to. The form is shown without the sheet's dialog: under Robolectric a text field in a dialog never goes idle. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class PluginSettingsFormTest {
    @get:Rule val compose = createComposeRule()
    private val words = OrganizationWords.forLanguage("en")
    private val rule = PanelRule("alerts", "No alert", RuleState.KEPT, RuleUnit.COUNT, "3", "0")
    private val held = HeldAttachment(3600, listOf("mark"), listOf(PluginLimit("alerts", "0")), JsonObject(emptyMap()))

    @Test fun aLimitTypedIsSentAndNothingIsWhileItCannotBeTaken() {
        val state = SettingsSheetState(held, listOf(rule), words)
        compose.setContent {
            InboxTheme { PluginSettingsForm(state.draft, state.fields, state.texts, state.typed, false, true, words, { state.draft = it }, state::write) }
        }
        compose.onNodeWithTag("plugin-limit-alerts").performScrollTo().performTextReplacement("7.5")
        compose.waitForIdle()
        assertNull(state.toSend)
        compose.onNodeWithTag("plugin-limit-alerts").performTextReplacement("7")
        compose.waitForIdle()
        assertEquals(listOf(PluginLimit("alerts", "7")), state.toSend?.limits)
    }
}
