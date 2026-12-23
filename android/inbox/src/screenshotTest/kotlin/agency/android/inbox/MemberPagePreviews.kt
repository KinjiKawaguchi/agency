package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.organization.*
import agency.android.client.node.Failure
import agency.android.client.organization.state.ActivityPage
import agency.android.client.organization.state.AgentState
import agency.android.client.organization.state.UnitEvent
import agency.android.client.organization.state.UnitRead
import agency.android.organization.OrganizationWords
import agency.android.client.organization.tasks.TaskItem
import agency.android.organization.member.Held
import agency.android.organization.member.HeldGroup
import agency.android.organization.member.HeldReading
import agency.android.organization.member.HeldRefs
import agency.android.organization.member.HeldTasks
import agency.android.organization.member.WaitingIn
import agency.android.organization.member.WaitingSection
import agency.android.organization.member.WaitingReading
import agency.android.organization.member.MemberNow
import agency.android.organization.member.MemberPage
import agency.android.organization.member.NowReading
import agency.android.organization.member.RecentTeam
import agency.android.organization.member.recentSectionOf
import agency.android.organization.state.FlowReading
import agency.android.organization.state.UnitTalkLinks
import agency.android.client.reading.Reading
import agency.android.client.talk.TalkableAgent
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.unit.dp
import java.time.Instant
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest

private fun unit(id: String, label: String, parent: String? = null, head: String? = null) =
    ChartUnit(id, label, parent, head, null, ChartHolds(0, 0), null, null, emptyList())

// alice (the viewer) is in 開発 and heads プロダクト; the agent is in 開発. Demo names only.
private val memberChart = OrganizationChart("acme", "Acme", 1, 2, null, "alice",
    listOf(unit("product", "プロダクト", head = "alice"), unit("dev", "開発", "product")),
    listOf(
        ChartMember("alice", "アリス", ChartMemberKind.PERSON, "member", "dev", null, listOf("product"), null),
        ChartMember("builder", "ビルダー", ChartMemberKind.AGENT, null, "dev", "alice", emptyList(), null)),
    emptyList())

@Composable private fun ShowMember(id: String, isRootNode: Boolean?) = InboxTheme {
    MemberPage(memberChart, id, "product", isRootNode, {}, {})
}

@PreviewTest @PhonePreviews @Composable fun MemberPageAgent() = ShowMember("builder", false)

@PreviewTest @PhonePreviews @Composable fun MemberPageAgentToTalkTo() = InboxTheme {
    val listed = TalkableAgent("acme", "dev", "開発", "builder", "ビルダー", false, orgAgent = "builder")
    MemberPage(memberChart, "builder", "product", false, {}, {}, links = UnitTalkLinks(Reading.Complete(listOf(listed))) {})
}
@PreviewTest @PhonePreviews @Composable fun MemberPageViewerOnTheRootNode() = ShowMember("alice", true)
@PreviewTest @PhonePreviews @Composable fun MemberPageNotFound() = ShowMember("nobody", false)

@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Composable fun MemberPageEnglish() = ShowMember("alice", true)

private val builderState = AgentState("builder", "builder-1", "working", "2026-12-08T11:00:00Z", "レビューの返事を書いています")
private val builder = memberChart.members.first { it.id == "builder" }.let { it.copy(team = "dev") }
private val busyFlow = FlowReading(UnitRead.Ready(ActivityPage("2026-12-08T12:00:00Z", emptyList(), false, "2026-12-08T12:00:00Z")), listOf(
    UnitEvent.Message("1", "2026-12-08T11:30:00Z", "builder-1", "アリス", "レビューが終わりました"),
    UnitEvent.Item("2", "2026-12-08T11:10:00Z", "itemAdded", "T-12", "ログイン画面の修正", "builder-1", null, null)))

private val previewNow = Instant.parse("2026-12-08T12:00:00Z")
private val noHeldRefs = HeldRefs(emptySet(), isAwaited = false)

@Composable private fun ShowNow(reading: NowReading, flow: FlowReading, member: ChartMember = builder, isViewer: Boolean = false) = InboxTheme {
    // What the page works out from its reads, for the one team "開発" that names the member by the name its state carries.
    val names = (reading as? NowReading.Known)?.state?.let { mapOf("dev" to it.name) }.orEmpty()
    val recent = if (member.kind == ChartMemberKind.AGENT || names.isNotEmpty())
        recentSectionOf(listOf(RecentTeam("dev", "開発")), names, mapOf("dev" to flow), reading == NowReading.Awaiting, noHeldRefs, previewNow) else null
    androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.padding(24.dp)) {
        MemberNow(member, isViewer, reading, recent, OrganizationWords.forLanguage("ja"))
    }
}

@PreviewTest @PhonePreviews @Composable fun MemberNowKnown() = ShowNow(NowReading.Known(builderState), busyFlow)
// The pull requests they opened and merged, among the rest of what moved under their name.
private val pullRequestFlow = FlowReading(busyFlow.answer, busyFlow.events + listOf(
    UnitEvent.Item("3", "2026-12-08T11:40:00Z", "prOpened", "T-12", "ログイン画面の修正", null, null, null, "builder-1"),
    UnitEvent.Item("4", "2026-12-08T11:50:00Z", "prMerged", "T-9", "検索の並び順", null, null, null, "builder-1"),
    UnitEvent.Item("5", "2026-12-08T11:55:00Z", "prMerged", "T-8", "別のエージェントの変更", null, null, null, "reviewer-1")))
@PreviewTest @PhonePreviews @Composable fun MemberNowPullRequests() = ShowNow(NowReading.Known(builderState), pullRequestFlow)

// Several teams read: each row says which team reported it, under that team's own name for the member, a move of a task they hold shows whichever team reports it, and a team that could not be read is named under the list.
private val severalTeams = listOf(RecentTeam("dev", "開発"), RecentTeam("docs", "文書"), RecentTeam("ops", "運用"))
private val severalTeamsSection = recentSectionOf(severalTeams, mapOf("dev" to "builder-1", "docs" to "writer-2"), mapOf(
    "dev" to busyFlow,
    "docs" to FlowReading(busyFlow.answer, listOf(UnitEvent.Item("6", "2026-12-08T11:45:00Z", "prOpened", "D-4", "手順書の見直し", null, null, null, "writer-2"),
        UnitEvent.Item("7", "2026-12-08T11:50:00Z", "statusChanged", "D-7", "用語集の更新", null, "next", "inProgress"))),
    "ops" to FlowReading(UnitRead.Failed(Failure.TRANSPORT), emptyList())), false, HeldRefs(setOf("D-7"), isAwaited = false), previewNow)
@PreviewTest @PhonePreviews @Composable fun MemberNowSeveralTeams() = InboxTheme {
    androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.padding(24.dp)) {
        MemberNow(builder, false, NowReading.Known(builderState), severalTeamsSection, OrganizationWords.forLanguage("ja"))
    }
}
@PreviewTest @PhonePreviews @Composable fun MemberNowNothingRecently() =
    ShowNow(NowReading.Known(builderState), FlowReading(busyFlow.answer, emptyList()))
@PreviewTest @PhonePreviews @Composable fun MemberNowTeamFailed() =
    ShowNow(NowReading.TeamFailed, FlowReading(UnitRead.Failed(Failure.TRANSPORT), emptyList()))
// No preview of the loading state: its bars are indeterminate, an animation that never goes idle for a screenshot.

private val alice = memberChart.members.first { it.id == "alice" }.copy(team = "dev")

// A person's page: the state the team gives them (the viewer's own page says it in the second person), and a person no team names.
@PreviewTest @PhonePreviews @Composable fun MemberNowViewer() =
    ShowNow(NowReading.Known(AgentState("alice", "alice-1", "working", "2026-12-08T11:00:00Z", "計画を書いています")), busyFlow, alice, isViewer = true)
@PreviewTest @PhonePreviews @Composable fun MemberNowPersonNotNamed() = ShowNow(NowReading.NotReported, FlowReading(busyFlow.answer, emptyList()), alice)

// The tasks a member holds, by project and by state, with the backlog as one line; and a member no team names. (No preview of the bar of the loading state.)
private fun task(ref: String, title: String, status: String) = TaskItem(ref, title, status, null, "builder-1", emptyList())
@Composable private fun ShowHeld(reading: HeldReading) = InboxTheme {
    androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.padding(24.dp)) {
        HeldTasks(memberChart, builder, reading, OrganizationWords.forLanguage("ja"), {}, { _, _ -> })
    }
}

@PreviewTest @PhonePreviews @Composable fun MemberHeldTasks() = ShowHeld(HeldReading.Known("dev", "builder-1", Held(listOf(
    HeldGroup("ログインの作り直し", listOf(task("T-12", "ログイン画面の修正", "inProgress"), task("T-14", "セッションの期限", "release"), task("T-15", "エラー文言の見直し", "next"))),
    HeldGroup(null, listOf(task("T-20", "依存の更新", "next")))), 3)))
@PreviewTest @PhonePreviews @Composable fun MemberHeldUnnamed() = ShowHeld(HeldReading.Unnamed)

// What waits for the viewer, by team; and a team that could not be read, named. (No preview of the bar of the loading state.)
@Composable private fun ShowWaiting(reading: WaitingReading.Known) = InboxTheme {
    androidx.compose.foundation.layout.Column(androidx.compose.ui.Modifier.padding(24.dp)) {
        WaitingSection(memberChart, reading, OrganizationWords.forLanguage("ja")) {}
    }
}

@PreviewTest @PhonePreviews @Composable fun MemberWaitingSome() = ShowWaiting(WaitingReading.Known(listOf(WaitingIn("product", 1), WaitingIn("dev", 2)), emptyList()))
@PreviewTest @PhonePreviews @Composable fun MemberWaitingPartial() = ShowWaiting(WaitingReading.Known(listOf(WaitingIn("product", 1)), listOf("dev")))
