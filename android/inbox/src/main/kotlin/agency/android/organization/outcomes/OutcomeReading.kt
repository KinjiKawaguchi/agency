package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.OutcomesRead
import agency.android.client.organization.outcomes.OutcomesReads
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal typealias OutcomesReading = Reading<OutcomesRead, Nothing>

/** The days the tab asks for: the most the node gives. */
internal const val OUTCOME_DAYS = 90

/** Only a node that says no hides the tab: one that has not answered yet, or failed to, keeps it, and its frame says what is the matter. */
internal fun outcomesTabShown(reading: OutcomesReading): Boolean = (reading as? Reading.Complete)?.value != OutcomesRead.Denied

/**
 * The org's numbers, read when the page starts and again each time the app comes to the front: they are not polled. A refusal ends the reads
 * for this page, and no source is the node's no.
 */
@Composable
internal fun rememberOutcomesReading(source: OutcomesReads?, org: String, attempt: Int, reads: CoroutineContext = Dispatchers.IO): OutcomesReading {
    var reading by remember(source, org) { mutableStateOf<OutcomesReading>(if (source == null) Reading.Complete(OutcomesRead.Denied) else Reading.Loading) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, lifecycle, attempt) {
        if (source == null) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(androidx.lifecycle.Lifecycle.State.STARTED) {
            if ((reading as? Reading.Complete)?.value == OutcomesRead.Denied) return@repeatOnLifecycle
            val answer = withContext(reads) { source.org(org, OUTCOME_DAYS) }
            reading = Reading.Complete(answer)
        }
    }
    return reading
}
