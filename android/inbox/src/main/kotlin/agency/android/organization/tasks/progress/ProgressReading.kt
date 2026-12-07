package agency.android.organization.tasks.progress

import agency.android.client.node.*
import agency.android.client.organization.progress.*
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.*

/** The progress read of one org, in the shared Reading states: the client's answer, refused or failed included, is what is complete. */
internal typealias ProgressReading = Reading<ProgressRead, Nothing>

private const val REFRESH_MS = 30_000L

/**
 * Read while the Projects view is drawn and the app is started, again every 30 seconds, as the web's query is. A refusal
 * or a sign-in failure ends the reads for this source, also after an answer was drawn. A read that failed with nothing read
 * is not read again until the owner asks (`attempt`), which starts from loading; a later read that fails keeps the answer.
 */
@Composable
internal fun rememberProgressReading(source: ProjectProgressReads?, org: String, attempt: Int, reads: CoroutineContext): ProgressReading {
    var reading by remember(source, org, attempt) {
        mutableStateOf<ProgressReading>(if (source == null) Reading.Complete(ProgressRead.Denied) else Reading.Loading)
    }
    // Kept across a stop and a start of the app: what ended the reads still holds when it comes back.
    var isEnded by remember(source, org, attempt) { mutableStateOf(source == null) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, lifecycle, attempt) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (isActive && !isEnded) {
                val result = withContext(reads) {
                    try { source.read(org) } catch (failure: NodeFailure) { ProgressRead.Failed(failure.reason) }
                }
                val held = (reading as? Reading.Complete)?.value as? ProgressRead.Ready
                reading = if (result is ProgressRead.Failed && held != null) Reading.Complete(held, result.reason.name)
                    else Reading.Complete(result)
                isEnded = result == ProgressRead.Denied ||
                    (result is ProgressRead.Failed && (held == null || result.reason == Failure.NOT_ADMITTED))
                if (!isEnded) delay(REFRESH_MS)
            }
        }
    }
    return reading
}
