package agency.android.inbox

import agency.android.client.held.HeldFields
import agency.android.client.held.HeldNames
import agency.android.client.held.approvalSentence
import agency.android.inbox.decision.*
import agency.android.inbox.held.HeldApprovalContent
import agency.android.inbox.item.*
import agency.android.inbox.layout.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Surface
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.Alignment
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

private fun decisionExample(): DecisionFlow {
    val item = sampleItem().copy(request = sampleItem().request.copy(document = null))
    return DecisionFlow(DecisionScope("https://node.example", item.accountId), session = "preview")
        .open(item).edit(item, ItemDraft(item.key, "go", "公開のあと、結果を確認します。"))
}

@Composable
private fun ShowConfirmation() {
    val item = sampleItem()
    val state = decisionExample()
    val confirmation = DecisionConfirmation(item, item.response(state.draft(item))!!, state.draft(item))
    InboxTheme { Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Surface(Modifier.widthIn(max = 460.dp).fillMaxWidth()) {
            ConfirmationContent(confirmation, InboxWords.forLanguage("ja"), {}, {})
        }
    } }
}

@Composable
private fun ShowHeldExplanation() {
    val item = sampleItem().let { it.copy(request = it.request.copy(document = null,
        context = "公開前に、もう一度確認する内容が増えました。この説明を読んでから決めてください。")) }
    val snapshot = sample().let { source -> source.copy(teams = source.teams.map { team ->
        team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
    }) }
    val words = InboxWords.forLanguage("ja")
    InboxTheme {
        InboxLayoutScreen(true, list = { InboxScreen(inboxReading(snapshot), InboxListState(), {}, {}, {}) }, item = { layout ->
            ItemPresentation(item, decisionExample().draft(item), false, {}, {}, {}, {}, {}, layout,
                listState = rememberLazyListState(if (layout.hasDecisionColumn) 1 else 2),
                afterHeader = { ExplanationChanged(words, {}) })
        })
    }
}

@Composable
private fun ShowRecentDecisions(problem: DecisionResult = DecisionResult.Retryable(java.time.Instant.parse("2026-12-01T12:00:00Z"))) {
    val item = sampleItem().let { it.copy(request = it.request.copy(document = null)) }
    val state = decisionExample().copy(confirmBefore = false)
    val first = state.request(item, item.response(state.draft(item))!!, true)
    val accepted = first.state.recent.single().copy(result = DecisionResult.Accepted, createdAt = "2026-12-01T12:00:00Z")
    val failedKey = item.key.copy(request = "r-2")
    val failed = accepted.copy(command = accepted.command.copy(id = "failed", response = accepted.response.copy(key = failedKey)),
        result = problem, item = item.copy(key = failedKey,
            request = item.request.copy(id = "r-2", title = "次の確認を始めますか？")))
    val entries = listOf(failed, accepted)
    val snapshot = sample().let { source -> source.copy(me = source.me.copy(rootChanges = emptyList()), teams = source.teams.map { team ->
        team.copy(view = team.view.copy(requests = listOf(item.request)), mine = listOf(item.request.id))
    }) }
    InboxTheme {
        InboxLayoutScreen(false, list = {
            InboxScreen(inboxReading(snapshot), InboxListState(), {}, {}, {}, recent = RecentDecisionGroup(entries, true, {}, {}))
        }, item = {})
    }
}

/** The confirmation before the device's key signs the approval of a held change: the sentence is the app's own, made from the fields the library read, never the node's words. */
@Composable
private fun ShowHeldApproval() {
    val words = InboxWords.forLanguage("ja")
    val names = HeldNames(units = mapOf("acme/web" to "Web"), kpis = mapOf("acme/signups" to "サインアップ数"))
    val change = HeldFields("setTarget", "acme", null, "alice", unit = "web", kpi = "signups", value = "500", by = "2026-12-31")
    InboxTheme { Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        Surface(Modifier.widthIn(max = 460.dp).fillMaxWidth()) {
            HeldApprovalContent("この変更を承認", checkNotNull(approvalSentence(change, names, words.held)), "承認すると、組織の鍵を持つノードがこの変更に署名します。", "承認する", "やめる", {}, {})
        }
    } }
}

@PreviewTest @PhonePreviews @Composable fun ConfirmPhone() = ShowConfirmation()
@PreviewTest @PhonePreviews @Composable fun HeldApprovalPhone() = ShowHeldApproval()
@PreviewTest @WideLayoutPreviews @Composable fun HeldApprovalWide() = ShowHeldApproval()
@PreviewTest @WideLayoutPreviews @Composable fun ConfirmWideContent() = ShowConfirmation()
@PreviewTest @PhonePreviews @Composable fun ChangedExplanationPhone() = ShowHeldExplanation()
@PreviewTest @WideLayoutPreviews @Composable fun ChangedExplanationWide() = ShowHeldExplanation()
@PreviewTest @ThreeColumnPreviews @Composable fun ChangedExplanationThreeColumns() = ShowHeldExplanation()
@PreviewTest @PhonePreviews @Composable fun RecentPhone() = ShowRecentDecisions()
@PreviewTest @WideLayoutPreviews @Composable fun RecentWide() = ShowRecentDecisions()
@PreviewTest @ThreeColumnPreviews @Composable fun RecentThreeColumns() = ShowRecentDecisions()
@PreviewTest @PhonePreviews @Composable fun ConfirmationSettings() {
    InboxTheme { Surface { DecisionConfirmationSetting(true, {}, InboxWords.forLanguage("ja"), Modifier.padding(16.dp)) } }
}

@PreviewTest @PhonePreviews @Composable fun RefusedPhone() = ShowRecentDecisions(
    DecisionResult.Refused(DecisionReason.fromNode("このリクエストはすでに終了しています。", 409)))
@PreviewTest @WideLayoutPreviews @Composable fun RefusedWide() = ShowRecentDecisions(
    DecisionResult.Refused(DecisionReason.fromNode("このリクエストはすでに終了しています。", 409)))
@PreviewTest @PhonePreviews @Composable fun ExpiredPhone() = ShowRecentDecisions(DecisionResult.Expired)
@PreviewTest @WideLayoutPreviews @Composable fun ExpiredWide() = ShowRecentDecisions(DecisionResult.Expired)

@PreviewTest @PhonePreviews @Composable fun SignInPhone() = ShowRecentDecisions(
    DecisionResult.Retryable(java.time.Instant.parse("2026-12-01T12:00:00Z"), kind = RetryKind.SIGN_IN))

@PreviewTest @PhonePreviews @Composable fun UnexpectedPhone() = ShowRecentDecisions(DecisionResult.Unexpected())
@PreviewTest @WideLayoutPreviews @Composable fun UnexpectedWide() = ShowRecentDecisions(DecisionResult.Unexpected())
