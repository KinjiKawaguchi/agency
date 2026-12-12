package agency.android.settings.speed

import agency.android.client.metrics.Metrics
import agency.android.client.metrics.MetricsRead
import agency.android.client.reading.Reading
import agency.android.settings.HomeReadState
import agency.android.settings.rememberHomeRead
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers

/** The period the row's own value is about: the last day, as the section's first period is. */
const val ROW_PERIOD_DAYS = 1

/** The node's measurements of the period the screen shows, the period, and the way to choose another or to read again after a failure. */
class SpeedState(val days: Int, val reading: Reading<MetricsRead, Nothing>, val choose: (Int) -> Unit, val retry: () -> Unit)

/**
 * The measurements for the period the person chose (the last day at first): read when the section is shown and again when the app returns to it, never in the background. Another period is
 * read afresh, and the numbers of the one before are not drawn under it.
 */
@Composable
fun rememberSpeed(source: (Int) -> MetricsRead, reads: CoroutineContext = Dispatchers.IO): SpeedState {
    var days by rememberSaveable { mutableIntStateOf(ROW_PERIOD_DAYS) }
    val read = rememberHomeRead(remember(source, days) { { source(days) } }, reads)
    return SpeedState(days, read.reading, { days = it }, read.retry)
}

/** The row's value: the measurements of the last day, read once for the list. */
@Composable
fun rememberSpeedValue(source: (Int) -> MetricsRead, reads: CoroutineContext = Dispatchers.IO): HomeReadState<MetricsRead> =
    rememberHomeRead(remember(source) { { source(ROW_PERIOD_DAYS) } }, reads)

/** The median of every read the node served in its own process over the period, as the bucket's upper bound the node gave; none when none was measured. */
fun medianOfReads(metrics: Metrics): Bound? = inNodeReads(metrics.series)?.p50
