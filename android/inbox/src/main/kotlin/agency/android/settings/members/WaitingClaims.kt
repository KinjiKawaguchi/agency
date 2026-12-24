package agency.android.settings.members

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

/** Whether a held change is the confirmation of the claim of `seat`. */
internal fun HeldChange.isConfirmationOf(seat: String): Boolean = fields?.kind == "claimSeat" && fields?.member == seat

/** Whether the confirmation of `claim` waits for the root key: the node lists it among the org's held changes, or has just answered that it holds it. */
internal fun isHeld(claim: WaitingClaim, held: List<HeldChange>, outcome: ClaimOutcome?): Boolean =
    outcome == ClaimOutcome.HELD || held.any { it.isConfirmationOf(claim.seat) }

/**
 * The people who wait for the owner: the seat, the browser's name, and the pairing code to compare with that person's screen. A confirmation that waits for the root key is said in place of
 * the button that sends it.
 */
@Composable
internal fun WaitingClaimRows(claims: List<WaitingClaim>, held: List<HeldChange>, state: SeatClaimsState, words: SettingsWords) {
    claims.forEach { claim ->
        val outcome = state.outcomes[claim.id]
        val isIdle = claim.id !in state.sending
        Column(Modifier.fillMaxWidth().testTag("claim-${claim.id}"), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(claim.seatLabel, style = MaterialTheme.typography.titleSmall)
            Text(claim.deviceLabel, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
            Text(words.text("members.claims.code"), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            Text(claim.pairingCode, style = MaterialTheme.typography.titleLarge, fontFamily = FontFamily.Monospace)
            val isWaitingForRoot = isHeld(claim, held, outcome)
            if (isWaitingForRoot) Text(words.text("members.held"), Modifier.testTag("claim-held-${claim.id}"), style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (!isWaitingForRoot) Button({ state.confirm(claim) }, Modifier.testTag("claim-confirm-${claim.id}"), enabled = isIdle) { Text(words.text("members.claims.confirm")) }
                OutlinedButton({ state.reject(claim) }, Modifier.testTag("claim-reject-${claim.id}"), enabled = isIdle) { Text(words.text("members.claims.reject")) }
            }
            if (outcome == ClaimOutcome.FAILED) Text(words.text("members.claims.failed"), color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
        }
    }
}
