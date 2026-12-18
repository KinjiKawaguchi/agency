package agency.android.settings

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What the settings hold of a read of the home node, and the way to ask again after a failure ([retry], which shows the bar again) or to read once more under what is shown ([refresh]). */
class HomeReadState<T>(val reading: Reading<T, Nothing>, val refresh: () -> Unit = {}, val retry: () -> Unit)

/**
 * A read of the home node for a row of the settings: made when the settings are shown and again when the app returns to them, never in the background and never polled. A sign-in end stops the
 * reads for good, and a retry after it asks nothing. The reads belong to `source`: another one starts afresh, and the answer of the old one is not shown while the new one is read.
 */
@Composable
fun <T> rememberHomeRead(source: () -> T, reads: CoroutineContext = Dispatchers.IO): HomeReadState<T> {
    var attempt by remember(source) { mutableIntStateOf(0) }
    var reading by remember(source) { mutableStateOf<Reading<T, Nothing>>(Reading.Loading) }
    var isEnded by remember(source) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, attempt) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (!isEnded) {
                val answer = withContext(reads) { readHome(source) }
                reading = answer.first
                if (answer.second) isEnded = true
            }
        }
    }
    return HomeReadState(reading, { if (!isEnded) attempt++ }) { if (!isEnded) { reading = Reading.Loading; attempt++ } }
}

/** One read: the reading, and whether the node ended the sign-in. */
internal fun <T> readHome(source: () -> T): Pair<Reading<T, Nothing>, Boolean> = try {
    Pair<Reading<T, Nothing>, Boolean>(Reading.Complete(source()), false)
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (failure: NodeFailure) {
    Pair(unreadable(failure.reason.name, failure), failure.reason == Failure.NOT_ADMITTED)
} catch (failure: Exception) {
    Pair(unreadable("UNREADABLE", failure), false)
}

private fun <T> unreadable(why: String, cause: Throwable): Reading<T, Nothing> =
    Reading.Unreadable<Nothing>(listOf(ReadFailure<Nothing>(why, cause = cause)))
