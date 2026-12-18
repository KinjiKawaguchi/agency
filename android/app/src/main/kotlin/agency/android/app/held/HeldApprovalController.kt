package agency.android.app.held

import agency.android.app.signing.SigningContext
import agency.android.client.held.HeldApprovalResult
import agency.android.client.held.HeldFields
import agency.android.client.held.HeldTermsResult
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.security.SecureRandom
import java.time.Instant
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import uniffi.agency_client_protocol.HeldChangeFields
import uniffi.agency_client_protocol.publicKeyDetails
import uniffi.agency_client_protocol.readHeldTerms

/** How long an approval lives, from the node's clock: the node takes at most ten minutes. */
internal const val APPROVAL_LIFE_SECONDS = 300L

/**
 * The approval of a held change, from the press on 「承認する」 to the node's answer. The terms are read once from the node and by the signing library once; the confirmation is drawn from that reading
 * and the same text is what the library makes the approval of. Nothing is sent but the one approval the person confirmed, signed under a prompt of its own, and a send is never made again.
 */
internal class HeldApprovalController(
    private val jobs: CoroutineScope,
    private val io: CoroutineDispatcher,
    private val terms: (HeldChangeKey) -> HeldTermsResult,
    private val send: (HeldChangeKey, String) -> HeldApprovalResult,
    private val nodeTime: () -> Instant,
    private val sign: suspend (HeldApprovalToSign) -> String,
    private val contextOf: (String) -> SigningContext?,
    private val isCurrent: () -> Boolean,
    private val random: SecureRandom = SecureRandom(),
) {
    var state: HeldApprovalState by mutableStateOf(HeldApprovalState.Idle)
        private set

    /**
     * Reads the terms of [change] and, when the library reads them and [sentenceOf] says the change in the screen's words, asks for the confirmation. [orgName] is the org as the person
     * knows it, which the prompt of the system shows.
     */
    fun ask(change: HeldChangeKey, orgName: String, sentenceOf: (HeldFields) -> String?) {
        if (state.isBusy()) return
        state = HeldApprovalState.Reading(change)
        jobs.launch(io) {
            val next = try { read(change, orgName, sentenceOf) }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { HeldApprovalState.NothingSent(change) }
            if (isCurrent()) state = next
        }
    }

    private fun read(change: HeldChangeKey, orgName: String, sentenceOf: (HeldFields) -> String?): HeldApprovalState {
        val text = (terms(change) as? HeldTermsResult.Read)?.json ?: return HeldApprovalState.NothingSent(change)
        val read = readHeldTerms(text)
        if (read.org != change.org || read.change.id != change.handle) return HeldApprovalState.NothingSent(change)
        val sentence = sentenceOf(read.change.toHeldFields()) ?: return HeldApprovalState.NothingSent(change)
        return HeldApprovalState.Confirming(change, text, sentence, orgName)
    }

    fun cancel() {
        if (state is HeldApprovalState.Confirming) state = HeldApprovalState.Idle
    }

    /** The person has read the result: back to the held change as it was. */
    fun dismiss() {
        if (!state.isBusy()) state = HeldApprovalState.Idle
    }

    fun confirm() {
        val confirming = state as? HeldApprovalState.Confirming ?: return
        state = HeldApprovalState.Sending(confirming.change)
        jobs.launch(io) {
            val next = try { approve(confirming) }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { HeldApprovalState.NothingSent(confirming.change) }
            if (isCurrent()) state = next
        }
    }

    private suspend fun approve(confirming: HeldApprovalState.Confirming): HeldApprovalState {
        val change = confirming.change
        val context = contextOf(change.org) ?: return HeldApprovalState.NothingSent(change)
        val at = nodeTime()
        val toSign = HeldApprovalToSign(context, confirming.terms, at.toString(), at.plusSeconds(APPROVAL_LIFE_SECONDS).toString(), once(),
            confirming.orgName, confirming.sentence)
        val document = try { sign(toSign) }
        catch (cancelled: CancellationException) { throw cancelled }
        catch (_: HeldApprovalUnavailable) { return HeldApprovalState.NothingSent(change) }
        return when (val answer = send(change, document)) {
            is HeldApprovalResult.Signed -> HeldApprovalState.Done(change, answer.version)
            is HeldApprovalResult.Refused -> HeldApprovalState.Refused(change, answer.reason)
            is HeldApprovalResult.Failed -> HeldApprovalState.NothingSent(change)
            HeldApprovalResult.NotKnown -> HeldApprovalState.NotKnown(change)
        }
    }

    /** 16 random bytes as 32 lowercase hex characters: an approval is taken once. */
    private fun once(): String = ByteArray(16).also(random::nextBytes).joinToString("") { "%02x".format(it) }
}

private fun HeldApprovalState.isBusy() = this is HeldApprovalState.Reading || this is HeldApprovalState.Sending

/** The fields the library read, as the screen's words are made from them: what the sentence says is what was read, nothing else. */
internal fun HeldChangeFields.toHeldFields() = HeldFields(
    kind, org, null, member, label, device, team, epic, kpi, replaces, unit, value, by, weeklyBudgetUsd?.toLong(), custody, changes.takeIf { it.isNotEmpty() },
    keyCustody, key, key?.let { runCatching { publicKeyDetails(it).pairingCode }.getOrNull() },
)
