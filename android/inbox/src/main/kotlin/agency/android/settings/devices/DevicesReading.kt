package agency.android.settings.devices

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.pairing.DeviceList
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

/** The account's devices as read, and the way to read them again after a failure. */
class DevicesState(val reading: Reading<DeviceList, Nothing>, val retry: () -> Unit)

/**
 * The account's devices, read when the settings are shown and again when the app returns to them, never in the background. A sign-in end stops the reads for good. The reads belong to
 * `source`: another one starts afresh, and the answer of the old one is not shown while the new one is read.
 */
@Composable
fun rememberDevices(source: () -> DeviceList, reads: CoroutineContext = Dispatchers.IO): DevicesState {
    var attempt by remember(source) { mutableIntStateOf(0) }
    var reading by remember(source) { mutableStateOf<Reading<DeviceList, Nothing>>(Reading.Loading) }
    var isEnded by remember(source) { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, attempt) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            if (!isEnded) {
                val answer = withContext(reads) { readDevices(source) }
                reading = answer.first
                if (answer.second) isEnded = true
            }
        }
    }
    return DevicesState(reading) { if (!isEnded) { reading = Reading.Loading; attempt++ } }
}

/** One read of the list: the reading, and whether the node ended the sign-in. */
internal fun readDevices(source: () -> DeviceList): Pair<Reading<DeviceList, Nothing>, Boolean> = try {
    Pair<Reading<DeviceList, Nothing>, Boolean>(Reading.Complete(source()), false)
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (failure: NodeFailure) {
    Pair(unreadable(failure.reason.name, failure), failure.reason == Failure.NOT_ADMITTED)
} catch (failure: Exception) {
    Pair(unreadable("UNREADABLE", failure), false)
}

private fun unreadable(why: String, cause: Throwable): Reading<DeviceList, Nothing> =
    Reading.Unreadable<Nothing>(listOf(ReadFailure<Nothing>(why, cause = cause)))
