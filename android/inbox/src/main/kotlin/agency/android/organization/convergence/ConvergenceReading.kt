package agency.android.organization.convergence

import agency.android.client.node.*
import agency.android.client.organization.convergence.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

/** The convergence read of one org, in the shared Reading states: the client's answer, refused or failed included, is what is complete. */
internal typealias ConvergenceReading = Reading<ConvergenceRead, Nothing>

internal const val CONVERGENCE_REFRESH_MS = 30_000L

/**
 * Read while the org screen is drawn and the app is started, again every 30 seconds, as the web's query is, so that a change arriving at a node is seen
 * without a reload. A refusal or a sign-in failure ends the reads for this source, also after an answer was drawn. A read that failed with nothing
 * read is not read again until the owner asks (`attempt`), which starts from loading; a later read that fails keeps the answer.
 */
@Composable
internal fun rememberConvergenceReading(source: ConvergenceReads, org: String, attempt: Int, reads: CoroutineContext): ConvergenceReading {
    var reading by remember(source, org, attempt) { mutableStateOf<ConvergenceReading>(Reading.Loading) }
    // Kept across a stop and a start of the app: what ended the reads still holds when it comes back.
    var isEnded by remember(source, org, attempt) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, lifecycle, attempt) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (isActive && !isEnded) {
                val result = withContext(reads) {
                    try { source.read(org) } catch (failure: NodeFailure) { ConvergenceRead.Failed(failure.reason) }
                }
                val held = (reading as? Reading.Complete)?.value as? ConvergenceRead.Ready
                reading = if (result is ConvergenceRead.Failed && held != null) Reading.Complete(held, result.reason.name)
                    else Reading.Complete(result)
                isEnded = result == ConvergenceRead.Denied ||
                    (result is ConvergenceRead.Failed && (held == null || result.reason == Failure.NOT_ADMITTED))
                if (!isEnded) delay(CONVERGENCE_REFRESH_MS)
            }
        }
    }
    return reading
}
