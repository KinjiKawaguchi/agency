package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.talk.*
import agency.android.talk.composer.*
import agency.android.talk.conversation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest

@Preview(name = "phone-ja-light", widthDp = 390, heightDp = 844, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-ja-dark", widthDp = 390, heightDp = 844, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "phone-en-light", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-en-dark", widthDp = 390, heightDp = 844, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "wide-ja-light", widthDp = 900, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-ja-dark", widthDp = 900, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "wide-en-light", widthDp = 900, heightDp = 900, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-en-dark", widthDp = 900, heightDp = 900, locale = "en", uiMode = Configuration.UI_MODE_NIGHT_YES)
annotation class ComposerPreviews

@Composable
private fun ComposerExample(draftSaveFailed: Boolean = false, draftUnreadable: Boolean = false, change: (MessageComposition) -> MessageComposition = { it }) {
    val japanese = LocalConfiguration.current.locales[0].language == "ja"
    val label = if (japanese) "アプリの開発" else "App builder"
    val scope = MessageScope("https://example.test", "alice", ConversationKey("acme", "app", "builder"))
    val draft = if (japanese) "公開されたら教えてください。" else "Please tell me when it is released."
    val state = change(MessageComposition(scope, label, MessageReadiness.READY).edit(draft))
    val answer = Conversation("acme", "app", if (japanese) "アプリ" else "App", "builder", label, false,
        listOf(ConversationEntry("m", "2026-01-01T09:00:00Z", "message",
            if (japanese) "一覧の表示は直りましたか。" else "Is the list ready?", state = "delivered"),
            ConversationEntry("r", "2026-01-01T09:01:00Z", "reply",
                if (japanese) "直しました。携帯電話の幅でも、項目を読めるようになっています。"
                else "Yes. The items can also be read on a phone.", inReplyTo = listOf("m"))), readAt = "now")
    InboxTheme {
        Column(Modifier.fillMaxSize()) {
            ConversationScreen(ConversationState(read = agency.android.client.reading.Reading.Complete(answer)), {}, {}, {},
                Modifier.weight(1f), active = false)
            MessageComposer(state, {}, {}, Modifier.padding(horizontal = 16.dp, vertical = 12.dp), onAdd = {},
                draftSaveFailed = draftSaveFailed, draftUnreadable = draftUnreadable)
        }
    }
}

@PreviewTest @ComposerPreviews @Composable
fun MessageReady() = ComposerExample()

@PreviewTest @ComposerPreviews @Composable
fun MessageSigning() = ComposerExample { it.begin().state }

@PreviewTest @ComposerPreviews @Composable
fun MessageNotKept() = ComposerExample { it.copy(problem = MessageProblem.KEEPING) }

@PreviewTest @ComposerPreviews @Composable
fun MessageNotAdded() = ComposerExample { it.copy(readiness = MessageReadiness.NOT_ADDED) }

@PreviewTest @ComposerPreviews @Composable
fun MessageTooLong() = ComposerExample { it.edit("Message ".repeat(501)) }

@PreviewTest @ComposerPreviews @Composable
fun MessageDraftNotKept() = ComposerExample(draftSaveFailed = true) { it.copy(problem = MessageProblem.SIGNING) }

@PreviewTest @ComposerPreviews @Composable
fun MessageDraftNotRead() = ComposerExample(draftUnreadable = true) { it.edit("") }
