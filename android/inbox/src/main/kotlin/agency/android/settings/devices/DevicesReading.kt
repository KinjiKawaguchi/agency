package agency.android.settings.devices

import agency.android.client.pairing.DeviceList
import agency.android.client.reading.Reading
import agency.android.settings.readHome
import agency.android.settings.rememberHomeRead
import androidx.compose.runtime.Composable
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers

/** The account's devices as read, and the way to read them again after a failure. */
class DevicesState(val reading: Reading<DeviceList, Nothing>, val refresh: () -> Unit = {}, val retry: () -> Unit)

/** The account's devices: the read of the home node that the settings make (`rememberHomeRead`). */
@Composable
fun rememberDevices(source: () -> DeviceList, reads: CoroutineContext = Dispatchers.IO): DevicesState =
    rememberHomeRead(source, reads).let { DevicesState(it.reading, it.refresh, it.retry) }

/** One read of the list: the reading, and whether the node ended the sign-in. */
internal fun readDevices(source: () -> DeviceList): Pair<Reading<DeviceList, Nothing>, Boolean> = readHome(source)
