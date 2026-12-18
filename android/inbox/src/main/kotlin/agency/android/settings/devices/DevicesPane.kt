package agency.android.settings.devices

import agency.android.client.pairing.DeviceList
import agency.android.client.text.shownLabel
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp

/** The most code points of a device's name that are drawn: the rest is cut. */
internal const val MOST_NAME = 200

/** One entry for each device of the account, whatever the number of orgs it is added to: its id is what makes it one. */
internal fun distinctDevices(list: DeviceList): List<Pair<String, String>> =
    list.orgs.flatMap { it.devices }.distinctBy { it.id }.map { it.id to shownName(it.label) }

/** How many devices the account has: the distinct ids over its orgs. */
fun deviceCount(list: DeviceList): Int = distinctDevices(list).size

internal fun shownName(label: String): String = shownLabel(label).let { text ->
    if (text.codePointCount(0, text.length) > MOST_NAME) text.substring(0, text.offsetByCodePoints(0, MOST_NAME)) else text
}

/**
 * The browsers and apps that can sign for the account, by their names: plain text, never a key. Where each is added and which one is this app are not said here.
 */
@Composable
fun DevicesPane(list: DeviceList, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        distinctDevices(list).forEach { (id, name) -> Text(name, Modifier.testTag("device-$id"), style = MaterialTheme.typography.bodyLarge) }
    }
}
