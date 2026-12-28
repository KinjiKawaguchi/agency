package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.talk.*
import agency.android.talk.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest

private val talkAgents = listOf(
    TalkableAgent("acme", "app", "アプリ", "builder", "アプリの開発", false, state = "working", unread = 2,
        last = LastEntry("2026-01-01T09:15:00Z", "reply", "公開前に確かめる項目をまとめました。まずは一覧の表示から確認します。")),
    TalkableAgent("acme", "app", "アプリ", "tester", "動作の確認", true, state = "idle", unread = 0,
        last = LastEntry("2026-01-01T09:10:00Z", "message", "携帯電話の幅でも、一覧の内容が読めるか確認してください。")),
    TalkableAgent("acme", "site", "サイト", "writer", "文章の確認", false, state = "away", unread = 0),
)
private val talkBase = ConversationList(talkAgents, emptyList())
private fun talkReady(answer: ConversationList = talkBase) = TalkListState(canSearch = true,
    canReadMarks = true, base = talkListReading(talkBase), answer = talkListReading(answer))

@Composable private fun ShowTalk(state: TalkListState) {
    InboxTheme { TalkListScreen(state, {}, {}, {}) }
}

@PreviewTest @PhonePreviews @WideLayoutPreviews @Composable
fun TalkListReady() = ShowTalk(talkReady())

@PreviewTest @PhonePreviews @WideLayoutPreviews @Composable
fun TalkListSearch() = ShowTalk(talkReady(ConversationList(listOf(talkAgents.first().copy(
    hit = SearchHit("reply-1", "2026-01-01T09:15:00Z", "reply", "一覧の内容を読み取ってから、条件に合う項目を表示します。"),
)), emptyList())).copy(query = "一覧"))

@PreviewTest @PhonePreviews @Composable
fun TalkListSearching() = ShowTalk(talkReady().copy(query = "一覧", asking = "一覧"))

@PreviewTest @PhonePreviews @Composable
fun TalkListFailed() = ShowTalk(talkReady().copy(query = "一覧", problem = TalkProblem.UNREACHABLE))

@PreviewTest @PhonePreviews @Composable
fun TalkListRereadFailed() = InboxTheme { TalkListScreen(talkReady().copy(problem = TalkProblem.UNREACHABLE), {}, {}, {},
    unreachable = "ホームノードを読み込めませんでした。接続を確認して、もう一度お試しください。") }

@PreviewTest @PhonePreviews @Composable
fun TalkListPartial() = ShowTalk(talkReady(talkBase.copy(unavailable = listOf(UnreadTeam("acme", "design")))))

@PreviewTest @PhonePreviews @Composable
fun TalkListLoading() = ShowTalk(TalkListState(canSearch = true))

@PreviewTest @PhonePreviews @Composable
fun TalkListEmpty() = ShowTalk(talkReady(ConversationList(emptyList(), emptyList())).copy(base = talkListReading(ConversationList(emptyList(), emptyList()))))

@PreviewTest @PhonePreviews @Composable
fun TalkListNoMatch() = ShowTalk(talkReady(ConversationList(emptyList(), emptyList())).copy(query = "見つからない言葉"))

@PreviewTest @PhonePreviews @Composable
fun TalkListUnavailable() = ShowTalk(TalkListState(access = TalkAccess.UNAVAILABLE))

// A node that lists conversations and offers neither search nor read marks: no search control, and no count even though the answer carries one.
@PreviewTest @PhonePreviews @Composable
fun TalkListNoSearch() = ShowTalk(TalkListState(base = talkListReading(talkBase), answer = talkListReading(talkBase)))

@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Composable fun TalkListEnglish() = ShowTalk(talkReady(ConversationList(listOf(
    talkAgents.first().copy(label = "App builder", teamLabel = "App", last = LastEntry("2026-01-01T09:15:00Z", "reply", "The list is ready to check.")),
), emptyList())).copy(query = "list", problem = TalkProblem.REFUSED))
