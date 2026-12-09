package agency.android.app.settings.devices

import agency.android.app.desk.HostState
import agency.android.client.reading.Reading
import agency.android.settings.SettingsReadFailed
import agency.android.settings.SettingsRow
import agency.android.settings.SettingsWords
import agency.android.settings.devices.DevicesPane
import agency.android.settings.devices.deviceCount
import agency.android.settings.devices.DevicesState
import agency.android.settings.devices.rememberDevices
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import agency.android.client.pairing.DeviceList

/** The account's devices as the admitted node lists them: none for a guest. */
@Composable
internal fun hostDevices(state: HostState): DevicesState? = state.devices?.let { rememberDevices(it) }

/**
 * The row of the browsers and apps that sign, for a member (the web offers it to everyone). Its value is how many the account has, from the list as it was read: a bar while it is read, and
 * 「読み込めません」 when it could not be. The pairing of this app stays in the inbox, where it is built; asking to remove a device waits for a way to sign that change.
 */
internal fun devicesSettingsRow(devices: DevicesState?, words: SettingsWords): SettingsRow? {
    val reading = devices?.reading ?: return null
    val value: Reading<String, Nothing> = when (reading) {
        is Reading.Complete -> Reading.Complete(words.text("values.count", "count" to deviceCount(reading.value)))
        Reading.Loading -> Reading.Loading
        is Reading.Partial, is Reading.Unreadable -> Reading.Unreadable(emptyList())
    }
    return SettingsRow("browsers", words.text("rows.browsers"), words.text("about.browsers"), value) {
        when (reading) {
            is Reading.Complete -> DevicesPane(reading.value, Modifier.weight(1f))
            Reading.Loading -> Unit
            is Reading.Partial, is Reading.Unreadable -> SettingsReadFailed(words, devices.retry)
        }
    }
}
