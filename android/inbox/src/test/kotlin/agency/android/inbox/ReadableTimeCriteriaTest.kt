package agency.android.inbox

import agency.android.client.inbox.SnapshotSource
import agency.android.inbox.decision.*
import agency.android.inbox.item.*
import androidx.compose.material3.Text
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import org.junit.Assert.*
import org.junit.Ignore
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-rUS-w390dp-h844dp")
class ReadableTimeCriteriaTest {
    @get:Rule val compose = createComposeRule()
    private val invalid = listOf("", "x", "9999999999999999", "2026-13-45T25:00:00Z")
    private val valid = "2026-12-01T12:00:00Z"
    private val reason = "First line\nSecond line"

    @Ignore("#1959")
    @Test fun unreadableTimeUsesEnglishWordsWithoutRawSemantics() = unknownTime("Time not known")

    @Ignore("#1959")
    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun unreadableTimeUsesJapaneseWordsWithoutRawSemantics() = unknownTime("時刻は分かりません")

    private fun unknownTime(expected: String) {
        val value = mutableStateOf(invalid.first())
        compose.setContent { InboxTheme { Text(inboxTime(value.value)) } }
        for (raw in invalid) {
            compose.runOnIdle { value.value = raw }
            compose.onNodeWithText(expected).assertExists()
            if (raw.isNotEmpty()) absentFromSemantics(raw)
        }
    }

    @Test fun readableTimeIsFormattedForTheReadersLocale() {
        compose.setContent { InboxTheme { Text(inboxTime(valid)) } }
        compose.onNodeWithText(formatted()).assertExists()
        absentFromSemantics(valid)
    }

    @Ignore("#1959")
    @Test fun staleCopyFormatsTheFetchedTimeAndKeepsTheReasonOnOneLine() {
        val words = InboxWords.forLanguage("en")
        compose.setContent { InboxTheme {
            InboxSourceNotice(source(valid, reason), "App", words, {})
        } }
        compose.onNodeWithText(words.text("replica.staleCopy", "when" to formatted(),
            "reason" to "First line?Second line")).assertExists()
        absentFromSemantics(valid)
        absentFromSemantics(reason)
    }

    @Ignore("#1959")
    @Test fun staleCopyCannotRevealAnUnreadableTime() = unknownSource("en", "Time not known")

    @Ignore("#1959")
    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun staleCopyUsesJapaneseUnknownTime() = unknownSource("ja", "時刻は分かりません")

    private fun unknownSource(language: String, unknown: String) {
        val words = InboxWords.forLanguage(language)
        val value = mutableStateOf(invalid.first())
        compose.setContent { InboxTheme {
            InboxSourceNotice(source(value.value, "Unavailable"), "App", words, {})
        } }
        for (raw in invalid) {
            compose.runOnIdle { value.value = raw }
            compose.onNodeWithText(words.text("replica.staleCopy", "when" to unknown,
                "reason" to "Unavailable")).assertExists()
            if (raw.isNotEmpty()) absentFromSemantics(raw)
        }
    }

    @Ignore("#1959")
    @Test fun neverReadKeepsTheReasonOnOneLine() {
        val words = InboxWords.forLanguage("en")
        compose.setContent { InboxTheme { InboxSourceNotice(source(null, reason), "App", words, {}) } }
        compose.onNodeWithText(words.text("replica.neverRead", "reason" to "First line?Second line")).assertExists()
        absentFromSemantics(reason)
    }

    @Ignore("#1959")
    @Test fun refusedDecisionDisplaysOneLineWithoutChangingTheKeptReason() {
        val item = fixtureItem()
        val draft = ItemDraft(item.key, "go", "")
        val command = DecisionCommand(DecisionScope("https://node.example", item.accountId), "session", "decision",
            item.response(draft)!!, DecisionNotes(item.request.title, "Release"))
        val recent = RecentDecision(command, item, draft,
            result = DecisionResult.Refused(DecisionReason.fromNode(reason, 409)))
        val words = InboxWords.forLanguage("en")
        compose.setContent { InboxTheme { RecentDecisions(listOf(recent), emptyList(), false, words, true, {}, {}) } }
        compose.onNodeWithText(words.text("decided.refusedLead")).assertExists()
        compose.onNodeWithText("First line?Second line").assertExists()
        absentFromSemantics(reason)
        assertEquals(reason, (recent.result as DecisionResult.Refused).reason.text)
        compose.onNodeWithContentDescription(words.text("decided.resendFor", "title" to item.request.title))
            .assertDoesNotExist()
    }

    @Test fun signInPauseIsShownOnceAtTheHeadOfAGroup() {
        val item = fixtureItem()
        val draft = ItemDraft(item.key, "go", "")
        val command = DecisionCommand(DecisionScope("https://node.example", item.accountId), "session", "decision",
            item.response(draft)!!, DecisionNotes(item.request.title, "Release"))
        val first = RecentDecision(command, item, draft,
            result = DecisionResult.Retryable(Instant.parse(valid), kind = RetryKind.SIGN_IN))
        val second = first.copy(command = command.copy(id = "decision-2"))
        val words = InboxWords.forLanguage("en")
        compose.setContent { InboxTheme { RecentDecisions(listOf(first, second), emptyList(), false, words, true, {}, {}) } }
        compose.onAllNodesWithText(words.text("decided.signInEnded")).assertCountEquals(1)
    }

    @Ignore("#1959")
    @Test fun retryableDecisionDisplaysOneLineWithoutChangingTheKeptReasonOrRetry() {
        val item = fixtureItem()
        val draft = ItemDraft(item.key, "go", "")
        val command = DecisionCommand(DecisionScope("https://node.example", item.accountId), "session", "decision",
            item.response(draft)!!, DecisionNotes(item.request.title, "Release"))
        val recent = RecentDecision(command, item, draft,
            result = DecisionResult.Retryable(Instant.parse(valid), DecisionReason.fromNode(reason, 503)))
        val words = InboxWords.forLanguage("en")
        compose.setContent { InboxTheme { RecentDecisions(listOf(recent), emptyList(), false, words, true, {}, {}) } }
        compose.onNodeWithText("First line?Second line").assertExists()
        absentFromSemantics(reason)
        assertEquals(reason, (recent.result as DecisionResult.Retryable).reason?.text)
        compose.onNodeWithContentDescription(words.text("decided.resendFor", "title" to item.request.title))
            .assertExists().assertIsEnabled()
    }

    private fun absentFromSemantics(raw: String) {
        compose.onAllNodes(hasText(raw, substring = true) or hasContentDescription(raw, substring = true),
            useUnmergedTree = true).assertCountEquals(0)
    }

    private fun source(at: String?, error: String) = SnapshotSource("replica", at, valid, error)

    private fun formatted(): String = DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT)
        .withLocale(Locale.US).withZone(ZoneId.systemDefault()).format(Instant.parse(valid))
}
