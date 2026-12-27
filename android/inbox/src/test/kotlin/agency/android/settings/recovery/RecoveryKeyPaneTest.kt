package agency.android.settings.recovery

import agency.android.client.organization.recovery.OrgRecoveryKey
import agency.android.client.organization.recovery.RecoveryKeyState
import agency.android.inbox.InboxTheme
import agency.android.settings.SettingsWords
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.ZoneId
import java.util.Locale
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class RecoveryKeyPaneTest {
    @get:Rule val compose = createComposeRule()
    private val en = SettingsWords.forLanguage("en")
    private val ja = SettingsWords.forLanguage("ja")
    private val utc = ZoneId.of("UTC")
    private fun key(org: String, state: RecoveryKeyState, madeAt: String? = null) = OrgRecoveryKey(org, org.replaceFirstChar { it.uppercase() }, state, madeAt)

    @Test fun theRowSaysTheWorstOfTheOrgsKeysInTheWebsWordsAndNothingForNoOrg() {
        assertEquals("Not made yet", recoveryKeyValue(listOf(key("a", RecoveryKeyState.MADE), key("b", RecoveryKeyState.NOT_MADE)), en))
        assertEquals("まだありません", recoveryKeyValue(listOf(key("a", RecoveryKeyState.MADE), key("b", RecoveryKeyState.NOT_MADE)), ja))
        assertEquals("分かりません", recoveryKeyValue(listOf(key("a", RecoveryKeyState.NOT_KNOWN)), ja))
        assertEquals("あります", recoveryKeyValue(listOf(key("a", RecoveryKeyState.MADE)), ja))
        assertNull(recoveryKeyValue(emptyList(), ja))
    }

    @Test fun eachStateIsASentenceWithTheDayWhenTheNodeSaidIt() {
        assertEquals("Acme のリカバリーキーがあります。", recoveryKeySentence(key("acme", RecoveryKeyState.MADE), ja, Locale.JAPAN, utc))
        assertEquals("Acme のリカバリーキーがあります。2026年12月3日 に作りました。", recoveryKeySentence(key("acme", RecoveryKeyState.MADE, "2026-12-03T12:00:00Z"), ja, Locale.JAPAN, utc))
        assertEquals("Acme のリカバリーキーはまだありません。", recoveryKeySentence(key("acme", RecoveryKeyState.NOT_MADE), ja, Locale.JAPAN, utc))
        assertEquals("このノードは、Acme のリカバリーキーがあるかどうかを答えませんでした。", recoveryKeySentence(key("acme", RecoveryKeyState.NOT_KNOWN), ja, Locale.JAPAN, utc))
        assertEquals("Dec 3, 2026", dayWithYear(java.time.Instant.parse("2026-12-03T12:00:00Z"), Locale.US, utc))
        assertEquals("2026年12月3日", dayWithYear(java.time.Instant.parse("2026-12-03T12:00:00Z"), Locale.JAPAN, utc))
        assertEquals("a day the node's time zone puts earlier is the viewer's", "2026年12月4日", dayWithYear(java.time.Instant.parse("2026-12-03T23:30:00Z"), Locale.JAPAN, ZoneId.of("Asia/Tokyo")))
    }

    @Test fun aPaneSaysEachOrgsKeyAndTheCommandThatMakesOrReplacesItAndWhereTheWordsAppearAndOffersNoButton() {
        compose.setContent { InboxTheme { RecoveryKeyPane(listOf(
            key("acme", RecoveryKeyState.NOT_MADE), key("lab", RecoveryKeyState.MADE, "2026-12-03T12:00:00Z"), key("club", RecoveryKeyState.NOT_KNOWN)), en) } }
        compose.onNodeWithText("Acme", substring = true).assertExists()
        compose.onNodeWithTag("recovery-command-acme").assertTextEquals("agency root-recovery --org acme")
        compose.onNodeWithTag("recovery-command-lab").assertTextEquals("agency root-recovery --org lab --replace")
        compose.onNodeWithTag("recovery-command-club").assertDoesNotExist()
        compose.onNodeWithText(en.text("recoveryKey.toMake")).assertExists()
        compose.onNodeWithText(en.text("recoveryKey.toReplace")).assertExists()
        compose.onNodeWithTag("recovery-words").assertTextEquals(en.text("recoveryKey.words"))
        compose.onAllNodes(hasClickAction()).assertCountEquals(0)
    }
}
