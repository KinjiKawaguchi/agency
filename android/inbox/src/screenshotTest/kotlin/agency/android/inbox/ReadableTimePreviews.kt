package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.inbox.SnapshotSource
import agency.android.inbox.decision.*
import agency.android.inbox.item.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest
import java.time.Instant

@Preview(name = "ja-light", widthDp = 390, heightDp = 1000, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "ja-dark", widthDp = 390, heightDp = 1000, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "en-light", widthDp = 390, heightDp = 1000, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "en-dark", widthDp = 390, heightDp = 1000, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class ReadableTimePreviews

private const val knownTime = "2026-12-01T12:00:00Z"
private const val nodeReason = "First line\nSecond line"

@PreviewTest @ReadableTimePreviews @Composable fun SourceTimes() {
    val words = InboxWords.forLanguage(LocalConfiguration.current.locales[0].language)
    InboxTheme { Surface { Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        for (at in listOf(knownTime, "2026-13-45T25:00:00Z", null)) {
            InboxSourceNotice(SnapshotSource("replica", at, knownTime, nodeReason), "App", words, {})
        }
    } } }
}

@PreviewTest @ReadableTimePreviews @Composable fun DecisionReasons() {
    val words = InboxWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val item = sampleItem()
    val draft = ItemDraft(item.key, "go", "")
    val command = DecisionCommand(DecisionScope("https://node.example", item.accountId), "session", "refused",
        item.response(draft)!!, DecisionNotes(item.request.title, "Release"))
    val refused = RecentDecision(command, item, draft,
        result = DecisionResult.Refused(DecisionReason.fromNode(nodeReason, 409)), createdAt = "x")
    val retryable = refused.copy(command = command.copy(id = "retryable"),
        result = DecisionResult.Retryable(Instant.parse(knownTime), DecisionReason.fromNode(nodeReason, 503)))
    InboxTheme { Surface { Column(Modifier.padding(16.dp)) {
        RecentDecisions(listOf(refused, retryable), emptyList(), false, words, true, {}, {})
    } } }
}
