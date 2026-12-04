package agency.android.app.desk

import agency.android.inbox.InboxTheme
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Ignore
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "ja-w360dp-h800dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Ignore("#1857: disconnect must include kept messages and drafts")
class DisconnectTalkWordsCriteriaTest {
    @get:Rule val compose = createComposeRule()
    @Test fun japaneseNamesOnlyWhatWillBeLostAndNeverInventsACount() = exercise(true)
    @Test @Config(qualifiers = "en-w360dp-h800dp") fun englishNamesOnlyWhatWillBeLostWithCatalogPlurals() = exercise(false)

    private fun exercise(ja: Boolean) {
        var snapshot by mutableStateOf(DisconnectSnapshot(emptySet()))
        compose.setContent { InboxTheme { DisconnectDialog(DisconnectPrompt.Confirm(snapshot), {}, {}) } }
        for (mask in 0..7) {
            compose.runOnIdle { snapshot = DisconnectSnapshot(if (mask and 1 != 0) setOf("decision") else emptySet(),
                if (mask and 2 != 0) setOf("message") else emptySet(), if (mask and 4 != 0) setOf("draft") else emptySet()) }
            compose.onNodeWithText((if (ja) DisconnectTalkWords.ja else DisconnectTalkWords.en)[mask]).assertIsDisplayed()
            compose.onNodeWithText(DisconnectTalkWords.message(ja, 0)).assertDoesNotExist()
            if (mask and 2 == 0) compose.onNodeWithText(DisconnectTalkWords.message(ja, 1)).assertDoesNotExist()
            else compose.onNodeWithText(DisconnectTalkWords.message(ja, 1)).performScrollTo().assertIsDisplayed()
            if (mask and 4 == 0) compose.onNodeWithText(DisconnectTalkWords.drafts(ja)).assertDoesNotExist()
            else compose.onNodeWithText(DisconnectTalkWords.drafts(ja)).performScrollTo().assertIsDisplayed()
        }
        for (count in listOf(1, 2, 11)) {
            compose.runOnIdle { snapshot = DisconnectSnapshot(emptySet(), (1..count).map { "$it" }.toSet()) }
            compose.onNodeWithText(DisconnectTalkWords.message(ja, count)).assertIsDisplayed()
        }
        compose.runOnIdle { snapshot = DisconnectSnapshot(emptySet(), null, null) }
        compose.onNodeWithText(DisconnectTalkWords.message(ja, null)).assertIsDisplayed()
        compose.onNodeWithText(DisconnectTalkWords.message(ja, 0)).assertDoesNotExist()
        compose.onNodeWithText(DisconnectTalkWords.drafts(ja)).performScrollTo().assertIsDisplayed()
    }
}
