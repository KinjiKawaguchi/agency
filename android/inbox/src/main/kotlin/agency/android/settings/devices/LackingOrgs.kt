package agency.android.settings.devices

import agency.android.client.pairing.DeviceList
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** The orgs of the account that do not list this app's key while at least one other does, and whether a request of this key waits (agency#2478). */
data class LackingOrgs(val orgs: List<String>, val isAsked: Boolean)

/**
 * The orgs of the list that do not hold [own] while another does: none when the key is in every org, or in none (the pairing of a key that is in no org is the inbox's), or when this app's key
 * is not known yet. A request of the key in the list means that it was asked for.
 */
fun lackingOrgs(list: DeviceList, own: String?): LackingOrgs? {
    if (own == null || list.orgs.none { org -> org.devices.any { it.publicKey == own } }) return null
    val missing = list.orgs.filter { org -> org.devices.none { it.publicKey == own } }.map { it.org }
    return if (missing.isEmpty()) null else LackingOrgs(missing, list.requests.any { it.publicKey == own })
}

/**
 * The orgs where this app is not added yet, said under the list of devices: what that means, and either the way to ask (the inbox's pairing card, opened on the first of them) or the wait with this
 * app's pairing code. The code is the key's own, never one a request says of itself.
 */
@Composable
internal fun LackingOrgsBlock(lacking: LackingOrgs, orgNames: Map<String, String>, words: SettingsWords, code: String?, onAddTo: (String) -> Unit, modifier: Modifier = Modifier) {
    val orgs = orgsList(lacking.orgs, orgNames, words)
    Column(modifier.fillMaxWidth().testTag("lacking-orgs"), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(words.text("devices.lacking.title", "orgs" to orgs), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
        if (lacking.isAsked) {
            Text(words.text("devices.lacking.waiting"), Modifier.testTag("lacking-waiting").semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodyMedium)
            if (code != null) {
                Text(words.text("devices.lacking.code"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(code, Modifier.testTag("lacking-code"), style = MaterialTheme.typography.headlineSmall)
            }
        } else {
            Text(words.text("devices.lacking.lead", "orgs" to orgs), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedButton(onClick = { onAddTo(lacking.orgs.first()) }, modifier = Modifier.testTag("lacking-add")) { Text(words.text("devices.lacking.ask", "orgs" to orgs)) }
        }
    }
}
