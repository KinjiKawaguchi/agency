package agency.android.inbox.decision

import agency.android.client.inbox.RefusedLater
import agency.android.client.text.*
import agency.android.inbox.InboxWords
import agency.android.inbox.inboxTime
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.unit.dp
import android.icu.text.RelativeDateTimeFormatter
import android.icu.util.ULocale
import java.time.Duration
import java.time.Instant
import java.util.Locale
import kotlinx.coroutines.delay

/**
 * The decisions of this session. A decision that did not reach the node is sent again by [DecisionSession] itself; `onRetry` sends it at once.
 * Decisions that wait for the sign-in have one button at the head of their group, which reads again as a pull of the list does: the read signs
 * in, and the decisions are then sent.
 */
data class RecentDecisionGroup(val entries: List<RecentDecision>, val canRetry: Boolean,
    val onRetry: (String) -> Unit, val onDiscard: (String) -> Unit)

/**
 * The decisions of this session, and those the team's node refused after the home node took them ([RefusedLater], from the node's log).
 * A refusal of a decision made here is said on its row; one made elsewhere or earlier has a row of its own.
 */
@Composable
internal fun RecentDecisions(entries: List<RecentDecision>, refusedLater: List<RefusedLater>, searching: Boolean, words: InboxWords,
    canRetry: Boolean, onRetry: (String) -> Unit, onDiscard: (String) -> Unit, onSignIn: () -> Unit = {}) {
    var folded by rememberSaveable { mutableStateOf(false) }
    val refusals = refusedLater.associateBy { it.id }
    val made = entries.map { envelopeId(it.command.id) }.toSet()
    val elsewhere = refusedLater.filter { it.id !in made }
    if (entries.isEmpty() && elsewhere.isEmpty()) return
    Column(Modifier.fillMaxWidth().testTag("recent-decisions"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        TextButton(onClick = { folded = !folded }, modifier = Modifier.fillMaxWidth()) {
            Text(if (folded && !searching) "›" else "⌄")
            Text(words.text("decided.title"), Modifier.weight(1f).padding(start = 8.dp).semantics { heading() })
            Text((entries.size + elsewhere.size).toString())
        }
        if (folded && !searching) return@Column
        entries.forEachIndexed { index, entry ->
            val signIn = isSignInPause(entry)
            val previousSignIn = index > 0 && isSignInPause(entries[index - 1])
            RecentDecisionRow(entry, refusals[envelopeId(entry.command.id)], words, canRetry, onSignIn.takeIf { signIn && !previousSignIn },
                { onRetry(entry.command.id) }, { onDiscard(entry.command.id) })
        }
        elsewhere.forEach { RefusedLaterRow(it, words) }
    }
}

/** The id a decision's envelope carries: its command id without the dashes, as the log lists it. */
internal fun envelopeId(commandId: String): String = commandId.replace("-", "")

private fun isSignInPause(entry: RecentDecision): Boolean = (entry.result as? DecisionResult.Retryable)?.kind == RetryKind.SIGN_IN

@Composable
private fun RecentDecisionRow(entry: RecentDecision, refused: RefusedLater?, words: InboxWords, canRetry: Boolean, onSignIn: (() -> Unit)?,
    onRetry: () -> Unit, onDiscard: () -> Unit) {
    val title = shownLabel(entry.item.request.title)
    OutlinedCard(Modifier.fillMaxWidth().testTag("recent:${entry.command.id}")) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(title, style = MaterialTheme.typography.titleSmall)
            Text(entry.choiceLabel?.let { words.text("thread.chose", "choice" to it) } ?: words.text("decided.commentOnly"))
            if (entry.response.text.isNotBlank()) Text(shownText(entry.response.text))
            if (entry.needsAttention) DecisionProblemRow(entry, title, words, canRetry, onSignIn, onRetry, onDiscard)
            else if (refused != null) RefusedLaterLines(refused, words)
            Text(inboxTime(entry.createdAt), style = MaterialTheme.typography.bodySmall)
            Text("${shownLabel(entry.item.orgLabel)} / ${shownLabel(entry.item.teamLabel)}", style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** A decision the team's node refused, made on another device or before this session: what the log says, and nothing to do. */
@Composable
private fun RefusedLaterRow(refused: RefusedLater, words: InboxWords) {
    OutlinedCard(Modifier.fillMaxWidth().testTag("refused-later:${refused.id}")) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(shownLabel(refused.title), style = MaterialTheme.typography.titleSmall)
            RefusedLaterLines(refused, words)
            Text(inboxTime(refused.decidedAt), style = MaterialTheme.typography.bodySmall)
            Text("${shownLabel(refused.orgLabel)} / ${shownLabel(refused.teamLabel)}", style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** The web's words for a refusal by the team's node: the tag, and the node's message in its sentence. */
@Composable
private fun RefusedLaterLines(refused: RefusedLater, words: InboxWords) {
    Text(words.text("decided.failed"), color = MaterialTheme.colorScheme.error)
    Text(words.text("decided.refused", "reason" to shownText(refused.message)), style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun DecisionProblemRow(entry: RecentDecision, title: String, words: InboxWords, canRetry: Boolean, onSignIn: (() -> Unit)?,
    onRetry: () -> Unit, onDiscard: () -> Unit) {
    val result = entry.result
    // A decision that did not reach the node is on its way: it is sent again by itself and says when; as in the web's tray, it can be sent
    // at once, and is not discarded.
    if (result is DecisionResult.Retryable && result.kind == RetryKind.SEND_AGAIN) {
        RetryingLines(entry.nextTryAt, result, words)
        Button(onClick = onRetry, enabled = canRetry, modifier = Modifier.semantics {
            contentDescription = words.text("decided.resendFor", "title" to title)
        }) { Text(words.text("decided.resend")) }
        return
    }
    Text(words.text("decided.failed"), color = MaterialTheme.colorScheme.error)
    val detail = when (result) {
        is DecisionResult.Refused -> words.text("decided.refusedLead")
        DecisionResult.Expired -> words.text("decided.expired")
        is DecisionResult.Unexpected -> words.text("decided.unconfirmed")
        // A group waiting for the sign-in says it once, at its head; its other rows show their tag alone.
        is DecisionResult.Retryable -> if (onSignIn != null) words.text("decided.signInEnded") else null
        else -> null
    }
    detail?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
    if (result is DecisionResult.Retryable) onSignIn?.let { signIn ->
        Button(onClick = signIn, enabled = canRetry) { Text(words.text("decided.signInAgain")) }
    }
    if (result is DecisionResult.Refused) result.reason.text?.let { Text(shownLabel(it), style = MaterialTheme.typography.bodySmall) }
    // With no option picked there were only words, and after a comment the request never left the list.
    Text(words.text(if (entry.response.choice == null) "decided.discardWordsNote" else "decided.discardNote"), style = MaterialTheme.typography.bodySmall)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        TextButton(onClick = onDiscard, modifier = Modifier.semantics {
            contentDescription = words.text("decided.discardFor", "title" to title)
        }) { Text(words.text("decided.discard")) }
    }
}

/** When a decision that did not reach the node is tried again, and the last reason the node gave, as a bare line. */
@Composable
private fun RetryingLines(nextTryAt: Instant?, result: DecisionResult.Retryable, words: InboxWords) {
    val locale = LocalConfiguration.current.locales[0]
    // The time is said again as it comes closer; a finite count of ticks, so that nothing runs once the try is long due.
    val now by produceState(Instant.now(), nextTryAt) { repeat(240) { delay(15_000); value = Instant.now() } }
    val until = nextTryAt?.let { Duration.between(now, it) }
    val line = when {
        until == null || until <= Duration.ZERO -> words.text("decided.retryingNow")
        until < Duration.ofMinutes(1) -> words.text("decided.retryingAt", "when" to words.text("recent.underMinute"))
        else -> words.text("decided.retryingAt", "when" to retryWhen(until, locale))
    }
    Text(line, style = MaterialTheme.typography.bodySmall)
    result.reason?.text?.let { Text(shownLabel(it), style = MaterialTheme.typography.bodySmall) }
}

/** A wait of a minute or more as the web says it (`Intl.RelativeTimeFormat`): in minutes under an hour, else in hours. */
internal fun retryWhen(until: Duration, locale: Locale): String {
    val formatter = RelativeDateTimeFormatter.getInstance(ULocale.forLocale(locale))
    val minutes = Math.round(until.toMillis() / 60_000.0)
    return if (minutes < 60) formatter.format(minutes.toDouble(), RelativeDateTimeFormatter.Direction.NEXT, RelativeDateTimeFormatter.RelativeUnit.MINUTES)
    else formatter.format(Math.round(until.toMillis() / 3_600_000.0).toDouble(), RelativeDateTimeFormatter.Direction.NEXT, RelativeDateTimeFormatter.RelativeUnit.HOURS)
}
