package agency.android.talk.conversation

import agency.android.client.talk.Conversation
import agency.android.client.talk.ConversationEntry
import androidx.compose.runtime.Composable

/** The app supplies local rows and composition; node-given entries and read marks remain the reader's. */
class ConversationWriting(val kept: List<ConversationEntry>, val onRead: (Conversation) -> Unit,
    val row: @Composable (ConversationEntry) -> Unit, val composer: @Composable () -> Unit, val showEmpty: Boolean = true)
