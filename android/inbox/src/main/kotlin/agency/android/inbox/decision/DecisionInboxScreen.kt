package agency.android.inbox.decision

import agency.android.client.inbox.*
import agency.android.client.reading.Reading
import agency.android.inbox.*
import agency.android.inbox.item.*
import agency.android.inbox.layout.InboxLayoutScreen
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/** Tag reads with their originating scope; a late read cannot enter another node/account session. */
data class DecisionInboxRead(val scope: DecisionScope, val read: InboxReading, val rereading: InboxRereading = InboxRereading())

/**
 * Reusable flow, not application wiring. ready must include the host's current signing/admission checks. The list keeps its own conditions; [asked] replaces them once, and
 * [onAskedShown] says it was taken. It starts from [initialList], what the list shown before this screen was there had come to.
 */
@Composable
fun DecisionInboxScreen(session: DecisionSession, source: DecisionInboxRead, ready: Boolean, onRetry: () -> Unit,
    onRootChange: (InboxEntry) -> Unit, modifier: Modifier = Modifier, canSign: (RequestKey) -> Boolean = { ready },
    extraSelection: (@Composable () -> Unit)? = null, onRequestOpen: () -> Unit = {}, heldNames: agency.android.client.held.HeldNames? = agency.android.client.held.HeldNames.NONE,
    asked: InboxConditions? = null, onAskedShown: () -> Unit = {}, initialList: InboxListState = InboxListState()) {
    key(session.state.session) {
        ObserveDecisionExpiry(session)
        val own = source.takeIf { it.scope == session.state.scope } ?: DecisionInboxRead(session.state.scope, Reading.Loading)
        DecisionInboxContent(session, own, ready, onRetry, onRootChange, modifier, canSign, extraSelection, onRequestOpen, heldNames, asked, onAskedShown, initialList)
    }
}

@Composable
private fun DecisionInboxContent(session: DecisionSession, source: DecisionInboxRead, ready: Boolean, onRetry: () -> Unit,
    onRootChange: (InboxEntry) -> Unit, modifier: Modifier, canSign: (RequestKey) -> Boolean,
    extraSelection: (@Composable () -> Unit)?, onRequestOpen: () -> Unit, heldNames: agency.android.client.held.HeldNames?,
    asked: InboxConditions?, onAskedShown: () -> Unit, initialList: InboxListState) {
    val state = session.state
    val read = source.read
    val failure = source.rereading.failure
    val snapshot = read.snapshotSoFar()
    val validScope = snapshot?.me?.account?.id == state.scope.account
    val item = if (validScope) state.selected?.let { snapshot.requestItem(it) } else null
    val language = LocalConfiguration.current.locales[0].language
    val words = remember(language) { InboxWords.forLanguage(language) }
    var list by remember { mutableStateOf(initialList) }
    LaunchedEffect(item) {
        session.change(item?.let { session.state.observe(it) } ?: session.state.copy(confirmation = null))
    }
    val recent = RecentDecisionGroup(if (validScope) state.recent else emptyList(), ready && validScope,
        { session.retry(it, ready && validScope) }, { session.discard(it) })
    InboxLayoutScreen(item != null || extraSelection != null, list = {
        InboxScreen(read, list, { list = it }, onRetry, heldNames = heldNames, asked = asked, onAskedShown = onAskedShown, rereading = source.rereading, onOpen = { entry ->
            if (entry.change != null) onRootChange(entry)
            else if (validScope) entry.request?.let { request ->
                snapshot.requestItem(RequestKey(entry.org, checkNotNull(entry.team), request.id))?.let { onRequestOpen(); session.change(session.state.open(it)) }
            }
        }, recent = recent)
    }, item = { layout ->
        // Where the list is beside it, the list says the failure; an item alone on the screen says it itself.
        val said = failure?.takeIf { !layout.isSplit }
        if (extraSelection != null) Column {
            said?.let { ReadFailureNotice(it, words.text("failed.retry"), onRetry, Modifier.padding(horizontal = 16.dp)) }
            extraSelection()
        } else item?.let { current ->
            DecisionItem(session, current, ready && validScope && canSign(current.key), words, layout, onRetry, said,
                { list = list.copy(conditions = list.conditions.copy(places = setOf("${current.key.org}/${current.key.team}"))) })
        }
    }, modifier = modifier)
}

@Composable
private fun DecisionItem(session: DecisionSession, item: RequestItem, ready: Boolean, words: InboxWords,
    layout: agency.android.inbox.layout.InboxLayout, onRetry: () -> Unit, failure: String?, onTeam: () -> Unit) {
    val state = session.state
    InboxItemScreen(item, state.draft(item), ready && !state.held(item),
        { session.change(session.state.edit(item, it)) }, { session.apply(session.state.request(item, it, ready)) },
        { session.change(session.state.copy(selected = null, confirmation = null)) }, onTeam, onRetry, layout = layout,
        afterHeader = {
            failure?.let { ReadFailureNotice(it, words.text("failed.retry"), onRetry) }
            if (state.held(item)) ExplanationChanged(words) { session.change(session.state.acknowledge(item)) }
        })
    state.confirmation?.takeIf { it.item.sameDecisionBasis(item) && !state.held(item) && ready && item.canAnswer }?.let { confirmation ->
        ConfirmDecision(confirmation, words, layout, { session.apply(session.state.confirm(item, ready, it)) },
            { session.change(session.state.copy(confirmation = null)) })
    }
}

@Composable
internal fun ExplanationChanged(words: InboxWords, onRead: () -> Unit) {
    val outline = MaterialTheme.colorScheme.outlineVariant
    Surface(Modifier.fillMaxWidth().testTag("explanation-changed").semantics { liveRegion = LiveRegionMode.Polite }) {
        Column(Modifier.drawBehind {
            drawRect(outline, style = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx()))))
        }.padding(12.dp)) {
            Text(words.text("explanation.changed"), style = MaterialTheme.typography.bodyMedium)
            TextButton(onClick = onRead, modifier = Modifier.testTag("explanation-read")) { Text(words.text("explanation.changedRead")) }
        }
    }
}
