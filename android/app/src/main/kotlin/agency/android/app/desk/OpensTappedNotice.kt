package agency.android.app.desk

import agency.android.app.notices.NoticeOpening
import agency.android.app.notices.noticeOpening
import agency.android.inbox.InboxWords
import agency.android.inbox.entries
import agency.android.inbox.snapshotSoFar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalConfiguration

/**
 * Opens what the notice the person tapped is of, once the host has read: [open] is given what to do, and the model is told the tap is done. A tap is answered once, with
 * opening or with nothing, and never stays to open something the person did not ask for later.
 */
@Composable
internal fun OpensTappedNotice(state: HostState, model: HostModel, talkDenied: Boolean, open: (NoticeOpening) -> Unit) {
    val target by model.noticeTarget.collectAsState()
    val words = InboxWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val heldNames = rememberHeldNames(state)
    val snapshot = state.read.snapshotSoFar()
    val opens by rememberUpdatedState(open)
    LaunchedEffect(target, state.busy, state.canTalk, snapshot) {
        val tapped = target ?: return@LaunchedEffect
        val opening = noticeOpening(tapped, snapshot?.entries(words, heldNames), state.canTalk && !talkDenied, isReading = state.busy)
        if (opening == NoticeOpening.Wait) return@LaunchedEffect
        model.noticeOpened()
        opens(opening)
    }
}
