package agency.android.settings.devices

import agency.android.client.pairing.DeviceList
import agency.android.settings.SettingsWords
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** The day a device was added, as the list says it (`12/02`); none when the node gave none or a time that cannot be read. */
internal fun addedDay(addedAt: String?, locale: Locale, zone: ZoneId = ZoneId.systemDefault()): String? {
    val at = addedAt?.let { runCatching { Instant.parse(it) }.getOrNull() } ?: return null
    return DateTimeFormatter.ofPattern(if (locale.language == "ja") "MM/dd" else "MMM d", locale).withZone(zone).format(at)
}

/**
 * The browsers and apps that can sign for the account, with the way to remove one: each by its name, this app's own marked 「この端末」, when it was added, and 「登録を解除」 on every other that this app
 * can remove (the owner's answer to t945: this app is removed from another device). Pressing it brings up the confirmation from below, which names the device and says what the removal costs; the
 * removal itself is the host's. Under a row are the lines it leaves; at the foot, what it came to. Below the list, where requests to add a device arrive.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DevicesRemovalPane(list: DeviceList, words: SettingsWords, removal: DeviceRemovalUi, modifier: Modifier = Modifier) {
    val locale = LocalConfiguration.current.locales[0]
    val state = removal.state
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
        deviceRows(list, removal.ownPublicKey).forEach { row ->
            Column(Modifier.fillMaxWidth().testTag("device-${row.id}"), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(row.name, style = MaterialTheme.typography.bodyLarge)
                        if (row.isThisDevice) Text(words.text("devices.thisDevice"), Modifier.testTag("device-mark-${row.id}"), style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.primary)
                        addedDay(row.addedAt, locale)?.let {
                            Text(words.text("devices.addedOn", "when" to it), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                    when (val action = rowActionOf(row, list, removal.ownPublicKey, removal.orgNames, words)) {
                        is RowAction.Remove ->
                            if (state.removing == row.publicKey) Text(words.text("devices.remove.removing"), Modifier.testTag("device-removing-${row.id}"), style = MaterialTheme.typography.bodyMedium)
                            else TextButton(onClick = { removal.onAsk(row) }, enabled = !state.isBusy, modifier = Modifier.testTag("device-remove-${row.id}")
                                .semantics { contentDescription = words.text("devices.remove.buttonFor", "label" to row.name) }) { Text(words.text("devices.remove.button")) }
                        is RowAction.Said -> Unit
                    }
                }
                (rowActionOf(row, list, removal.ownPublicKey, removal.orgNames, words) as? RowAction.Said)?.note?.let {
                    Text(it, Modifier.testTag("device-note-${row.id}"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                state.notes[row.publicKey].orEmpty().forEach {
                    Text(it, Modifier.testTag("device-told-${row.id}").semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
        lackingOrgs(list, removal.ownPublicKey)?.let { LackingOrgsBlock(it, removal.orgNames, words, removal.ownCode, removal.onAddTo) }
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(words.text("devices.requests.title"), Modifier.testTag("requests-title"), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
            Text(words.text("devices.requests.lead"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedButton(onClick = removal.onOpenInbox, modifier = Modifier.testTag("requests-open")) { Text(words.text("devices.requests.open")) }
        }
        state.notice?.let {
            Text(it.text, Modifier.testTag("removal-notice").semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium,
                color = if (it.isError) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurface)
        }
    }
    state.confirming?.let { RemovalSheetView(removalSheet(it, removal.orgNames, words), removal) }
}

/** The confirmation, from below: the device by its name and pairing code, where it goes from, what it costs among the decisions the node holds, and the prompts to come. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RemovalSheetView(sheet: RemovalSheet, removal: DeviceRemovalUi) {
    ModalBottomSheet(onDismissRequest = removal.onCancel, modifier = Modifier.testTag("removal-sheet")) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(sheet.title, Modifier.testTag("removal-title"), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Text(sheet.body, Modifier.testTag("removal-body"), style = MaterialTheme.typography.bodyMedium)
            sheet.fromOrgs?.let { Text(it, Modifier.testTag("removal-orgs"), style = MaterialTheme.typography.bodyMedium) }
            sheet.stillIn?.let { Text(it, Modifier.testTag("removal-still-in"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            if (sheet.counts.isNotEmpty()) Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.tertiaryContainer, RoundedCornerShape(12.dp)).padding(12.dp)
                .testTag("removal-counts"), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                sheet.counts.forEach { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onTertiaryContainer) }
            }
            Text(sheet.authCount, Modifier.testTag("removal-auth"), style = MaterialTheme.typography.bodyMedium)
            Button(onClick = removal.onConfirm, modifier = Modifier.fillMaxWidth().testTag("removal-confirm")) { Text(sheet.confirm) }
            OutlinedButton(onClick = removal.onCancel, modifier = Modifier.fillMaxWidth().testTag("removal-cancel")) { Text(sheet.cancel) }
        }
    }
}
