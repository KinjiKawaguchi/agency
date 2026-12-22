package agency.android.organization.state

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.custody.*
import agency.android.organization.OrganizationWords
import agency.android.organization.budget.Muted
import agency.android.organization.budget.Notice
import agency.android.organization.plugins.PluginOutcome
import agency.android.organization.plugins.outcomeText
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/**
 * 「エージェントに書けるブラウザやアプリ」 on a team's State tab: what the org's definition says ([custody], none when it says nothing), and the owner's change of it. The setting shown is
 * the chart's until the signed version is read, never the one asked for; while a change waits for the root key there is no button.
 */
@Composable
internal fun TalkCustodyCard(custody: List<String>?, controls: TalkCustodyControls, words: OrganizationWords) {
    OutlinedCard(Modifier.fillMaxWidth().testTag("talk-custody")) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(words.text("teamTalk.title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.semantics { heading() })
            when (controls.read) {
                null -> LinearProgressIndicator(Modifier.width(120.dp).height(3.dp).testTag("talk-custody-loading"))
                is TalkCustodyRead.Ready -> TalkCustodySetting(custody, controls, words)
                else -> {
                    Text(words.text("readFailed"))
                    TextButton(controls.onRetry, Modifier.testTag("talk-custody-retry")) { Text(words.text("retry")) }
                }
            }
        }
    }
}

@Composable
private fun TalkCustodySetting(custody: List<String>?, controls: TalkCustodyControls, words: OrganizationWords) {
    val letsBrowsers = letsBrowsersWrite(custody)
    val now = if (custody == null) "teamTalk.orgSaysNothing" else if (letsBrowsers) "teamTalk.browsersToo" else "teamTalk.hardwareOnly"
    Text(words.text(now), Modifier.testTag("talk-custody-now"))
    val held = controls.held
    if (held != null) {
        Notice(Modifier.testTag("talk-custody-held").semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }) {
            held.letsBrowsers?.let { Text(words.text(if (it) "teamTalk.waitingBrowsers" else "teamTalk.waitingHardware")) }
            Text(words.text("goal.edit.inInbox"))
        }
        return
    }
    talkCustodyOutcome(controls.outcome, words)?.let { Muted(it, Modifier.testTag("talk-custody-outcome").semantics { liveRegion = LiveRegionMode.Polite }) }
    if (!letsBrowsers) Muted(words.text("teamTalk.browserCaution"))
    val isRefused = controls.outcome.let { it is OrgChangeWrite.Refused && (it.status == 403 || it.status == 404) }
    OutlinedButton({ controls.onSet(!letsBrowsers) }, Modifier.testTag("talk-custody-change"), enabled = !controls.isWorking && !isRefused) {
        Text(words.text(if (letsBrowsers) "teamTalk.onlyHardware" else "teamTalk.letBrowsers"))
    }
}

/** What the last request came to, in words: nothing for one that was taken. */
private fun talkCustodyOutcome(outcome: OrgChangeWrite?, words: OrganizationWords): String? {
    val said = when (outcome) {
        null, is OrgChangeWrite.Held, is OrgChangeWrite.Changed -> return null
        is OrgChangeWrite.Refused -> if (outcome.status == 503) return words.text("teamTalk.busy") else PluginOutcome.Refused(outcome.status, outcome.reason)
        is OrgChangeWrite.Failed -> PluginOutcome.Failed(outcome.reason)
        OrgChangeWrite.NotKnown -> PluginOutcome.NotKnown
    }
    return outcomeText(said, words.text("teamTalk.notChanged"), words)
}
