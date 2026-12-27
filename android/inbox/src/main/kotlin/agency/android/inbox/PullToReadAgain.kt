package agency.android.inbox

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop

/** How a list stands to a later read: [isAsked] while one the person asked for runs, [failure] why the last one failed. */
data class InboxRereading(val isAsked: Boolean = false, val failure: String? = null)

/**
 * Reads the list in [content] again when it is pulled down from its top. The indicator runs while a read the person asked for
 * does ([isAsked]): a read the app starts by itself shows none. [reading] is what a screen reader is told meanwhile.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PullToReadAgain(isAsked: Boolean, reading: String, onPull: () -> Unit, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val pull = rememberPullToRefreshState()
    val haptic = LocalHapticFeedback.current
    val asked by rememberUpdatedState(isAsked)
    // Felt once each time the pull passes the point where letting go reads.
    LaunchedEffect(pull) {
        snapshotFlow { pull.distanceFraction >= 1f }.distinctUntilChanged().drop(1).collect { isPast ->
            if (isPast && !asked) haptic.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
        }
    }
    PullToRefreshBox(isRefreshing = isAsked, onRefresh = onPull, modifier = modifier.testTag("pull-to-read-again"), state = pull) {
        content()
        if (isAsked) Box(Modifier.size(1.dp).semantics { contentDescription = reading; liveRegion = LiveRegionMode.Polite })
    }
}

/** The same read as an action a screen reader offers on what it has in focus, for a person who cannot pull. */
fun Modifier.readsAgain(label: String, onReadAgain: () -> Unit): Modifier =
    semantics { customActions = listOf(CustomAccessibilityAction(label) { onReadAgain(); true }) }

/** Why the last read failed, at the top of what it left standing, with the button that reads again. */
@Composable
fun ReadFailureNotice(why: String, retry: String, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.testTag("read-failure")) {
        Text(why, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
        TextButton(onClick = onRetry) { Text(retry) }
    }
}
