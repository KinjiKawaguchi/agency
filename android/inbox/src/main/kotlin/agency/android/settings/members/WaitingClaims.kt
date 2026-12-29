package agency.android.settings.members

import agency.android.client.organization.claims.ScreenPrompt
import agency.android.client.organization.claims.WaitingClaim
import agency.android.client.organization.members.HeldChange
import agency.android.settings.SettingsWords
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp

/**
 * Whether a held change is the confirmation of `claim`: of its seat, and of the key its person sent, since a confirmation held for an earlier person stays when that claim goes. The held change
 * names the key by its device id, `d-` and the pairing code without dashes.
 */
internal fun HeldChange.isConfirmationOf(claim: WaitingClaim): Boolean =
    fields?.kind == "claimSeat" && fields?.member == claim.seat && fields?.device == "d-" + claim.pairingCode.replace("-", "")

/** What the owner's answer is kept under: the claim and the code it was sent with, so that it never stands for the next person on the seat. */
internal val WaitingClaim.answerKey: String get() = "$id/$pairingCode"

/** Whether the confirmation of `claim` waits for the root key: the node lists it among the org's held changes, or has just answered that it holds it. */
internal fun isHeld(claim: WaitingClaim, held: List<HeldChange>, outcome: ClaimOutcome?): Boolean =
    outcome == ClaimOutcome.HELD || held.any { it.isConfirmationOf(claim) }

/**
 * The people who wait for the owner: the seat, the browser's name, and the pairing code to compare with that person's screen. A confirmation that waits for the root key is said in place of
 * the button that sends it. While the node asks on its own screen, that is said and no confirm is offered; where a confirm would raise that prompt, the button is offered again.
 */
@Composable
internal fun WaitingClaimRows(claims: List<WaitingClaim>, held: List<HeldChange>, state: SeatClaimsState, words: SettingsWords) {
    claims.forEach { claim ->
        val outcome = state.outcomes[claim.answerKey]
        val isIdle = claim.id !in state.sending
        Column(Modifier.fillMaxWidth().testTag("claim-${claim.id}"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(claim.seatLabel, style = MaterialTheme.typography.titleSmall)
            Text(claim.deviceLabel, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
            Text(words.text("members.claims.code"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            Text(claim.pairingCode, style = MaterialTheme.typography.titleLarge, fontFamily = FontFamily.Monospace)
            val isAsking = claim.screenPrompt == ScreenPrompt.UP
            val isWaitingForRoot = claim.screenPrompt != null || isHeld(claim, held, outcome)
            val isConfirmable = !isWaitingForRoot || claim.screenPrompt == ScreenPrompt.READY
            if (isAsking) Text(words.text("members.claims.onMac"), Modifier.testTag("claim-asking-${claim.id}"), style = MaterialTheme.typography.bodyMedium)
            else if (isWaitingForRoot) Text(words.text("members.held"), Modifier.testTag("claim-held-${claim.id}"), style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (isConfirmable) Button({ state.confirm(claim) }, Modifier.testTag("claim-confirm-${claim.id}"), enabled = isIdle) { Text(words.text("members.claims.confirm")) }
                OutlinedButton({ state.reject(claim) }, Modifier.testTag("claim-reject-${claim.id}"), enabled = isIdle) { Text(words.text("members.claims.reject")) }
            }
            if (outcome == ClaimOutcome.FAILED) Text(words.text("members.claims.failed"), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
        }
    }
}
