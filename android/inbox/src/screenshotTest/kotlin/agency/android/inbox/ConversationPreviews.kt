package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.talk.*
import agency.android.talk.*
import agency.android.talk.conversation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

private val chat = Conversation("acme", "app", "アプリ", "builder", "アプリの開発", false, listOf(
    ConversationEntry("m1", "2026-01-01T09:00:00Z", "message", "一覧の表示は直りましたか。", state = "delivered"),
    ConversationEntry("r1", "2026-01-01T09:01:00Z", "reply", "直しました。携帯電話の幅でも、項目を読めるようになっています。", inReplyTo = listOf("m1")),
    ConversationEntry("m2", "2026-01-01T09:02:00Z", "message", "公開されたら教えてください。", state = "delivered"),
    ConversationEntry("r2", "2026-01-01T09:03:00Z", "reply", "はい。公開されたら、ここに書きます。", inReplyTo = listOf("m2")),
), state = "working", readAt = "2026-01-01T09:04:00Z")
private fun chatState(answer: Conversation = chat) = ConversationState(conversation = answer, read = agency.android.client.reading.Reading.Unreadable(emptyList()))

@Composable private fun ShowConversation(state: ConversationState) {
    val agents = ConversationList(listOf(TalkableAgent("acme", "app", "アプリ", "builder", "アプリの開発", false,
        state = "working", unread = 0, last = LastEntry("2026-01-01T09:03:00Z", "reply", "公開されたら、ここに書きます。")), TalkableAgent("acme", "site", "サイト", "writer", "文章の確認", true,
        state = "idle", unread = 3, last = LastEntry("2026-01-01T08:00:00Z", "reply", "文章を確認しました。"))), emptyList())
    InboxTheme {
        BoxWithConstraints {
            val split = maxWidth >= 720.dp
            Row {
                if (split) {
                    Box(Modifier.width(340.dp)) { TalkListScreen(TalkListState(canSearch = true, canReadMarks = true,
                        base = agents, answer = agents, read = agency.android.client.reading.Reading.Unreadable(emptyList())), {}, {}, {}) }
                    VerticalDivider()
                }
                ConversationScreen(state, {}, {}, {}, Modifier.weight(1f), active = false)
            }
        }
    }
}

@PreviewTest @PhonePreviews @WideLayoutPreviews @Composable
fun TalkConversationReady() = ShowConversation(chatState())

@PreviewTest @PhonePreviews @WideLayoutPreviews @Composable
fun TalkConversationHeld() = ShowConversation(chatState(chat.copy(entries = chat.entries.dropLast(1) +
    ConversationEntry("held", "2026-01-01T09:03:00Z", "held", inReplyTo = listOf("m2")))))

@PreviewTest @PhonePreviews @Composable
fun TalkConversationAway() = ShowConversation(chatState(chat.copy(state = "away", isAwaitingReply = true)))

@PreviewTest @PhonePreviews @Composable
fun TalkConversationLoading() = ShowConversation(ConversationState())

@PreviewTest @PhonePreviews @Composable
fun TalkConversationEmpty() = ShowConversation(chatState(chat.copy(entries = emptyList())))

@PreviewTest @PhonePreviews @Composable
fun TalkConversationNotRead() = ShowConversation(chatState(chat.copy(entries = emptyList(), readAt = null)))

@PreviewTest @PhonePreviews @Composable
fun TalkConversationMissing() = ShowConversation(ConversationState(read = agency.android.client.reading.Reading.Unreadable(emptyList()), problem = ConversationProblem.NOT_FOUND))

@PreviewTest @PhonePreviews @Composable
fun TalkConversationReadFailed() = ShowConversation(chatState().copy(problem = ConversationProblem.READ))

@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Composable fun TalkConversationEnglish() = ShowConversation(chatState(chat.copy(label = "App builder", teamLabel = "App",
    entries = listOf(chat.entries[0].copy(text = "Is the list ready?"), chat.entries[1].copy(text = "Yes. It can also be read on a phone.")))))
