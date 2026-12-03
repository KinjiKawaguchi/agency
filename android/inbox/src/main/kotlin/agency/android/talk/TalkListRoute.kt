package agency.android.talk

import agency.android.client.talk.ConversationClient
import agency.android.client.talk.ConversationKey
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier

/** Recreate the client on admission changes. Opening a row does not mark any entry read. */
@Composable
fun TalkListRoute(client: ConversationClient, onOpen: (ConversationKey) -> Unit, modifier: Modifier = Modifier) {
    key(client) {
        val scope = rememberCoroutineScope()
        val session = remember { TalkListSession(client, scope) }
        DisposableEffect(session) { onDispose { session.close() } }
        val state by session.state.collectAsState()
        TalkListScreen(state, session::changeQuery, session::refresh, onOpen, modifier)
    }
}
