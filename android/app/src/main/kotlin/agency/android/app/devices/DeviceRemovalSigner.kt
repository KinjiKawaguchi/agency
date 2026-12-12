package agency.android.app.devices

import agency.android.app.signing.DecisionKeys
import agency.android.app.signing.SigningContext
import agency.android.app.signing.SigningOperation
import agency.android.client.pairing.OrgRemoval
import agency.android.client.text.shownLabel
import java.security.Signature
import kotlinx.coroutines.CancellationException
import uniffi.agency_client_protocol.PreparedDeviceChange
import uniffi.agency_client_protocol.prepareDeviceRemoval

/**
 * The removal of one device from one org, frozen before the prompt. [removal] is the plan's line for that org (the device's id there, and this app's own id there, which is the id that
 * signs); [label] is the device's name as the person saw it, shown in the prompt and signed nowhere; [at] is the time the host chose.
 */
internal data class DeviceRemovalToSign(
    val context: SigningContext, val removal: OrgRemoval, val label: String, val at: String,
    /** What the prompt says besides the device's name: the org by its name, which prompt of how many this is, and the device's pairing code. */
    val orgName: String = context.org, val position: Int = 1, val total: Int = 1, val pairingCode: String = "",
) {
    override fun toString(): String = "DeviceRemovalToSign"
}

/** What the prompt shows: the device by the name the person saw and its pairing code, and the org it is removed from by its name, with which prompt of how many this is (the owner's answer to lhja). */
internal data class DeviceRemovalConfirmation(val label: String, val org: String, val position: Int = 1, val total: Int = 1, val pairingCode: String = "") {
    override fun toString(): String = "DeviceRemovalConfirmation"
}

internal fun interface DeviceRemovalAuthentication {
    suspend fun authenticate(signature: Signature, confirmation: DeviceRemovalConfirmation): Signature?
}

/**
 * Builds the signed removal of one device from one org through the signing library, which is the only place the signed bytes are made. The change names this app's account, the org of the
 * signing context and the device the plan names; it is signed by this app's key under the id the plan gives that key in the org, and that must be the id of the context. Returns the signed
 * document, which the host sends once and never again by itself.
 */
internal class DeviceRemovalSigner(private val keys: DecisionKeys, private val authentication: DeviceRemovalAuthentication, private val current: () -> SigningContext?) {
    suspend fun sign(removal: DeviceRemovalToSign): String = try {
        prepare(removal).use { prepared ->
            val confirmation = DeviceRemovalConfirmation(shownLabel(removal.label), shownLabel(removal.orgName), removal.position, removal.total, shownLabel(removal.pairingCode))
            SigningOperation(keys, current).complete(removal.context, prepared.signingText(),
                { authentication.authenticate(it, confirmation) }, prepared::completed)
        }
    } catch (cancelled: CancellationException) { throw cancelled }
    catch (cancelled: DeviceRemovalCancelled) { throw cancelled }
    catch (_: Exception) { throw DeviceRemovalUnavailable() }
    catch (_: LinkageError) { throw DeviceRemovalUnavailable() }

    private fun prepare(removal: DeviceRemovalToSign): PreparedDeviceChange {
        val context = removal.context
        require(removal.removal.org == context.org)
        require(removal.removal.signerId == context.deviceId)
        return prepareDeviceRemoval(context.org, context.scope.account, removal.removal.deviceId, removal.at, context.deviceId, context.publicKey)
    }
}

internal open class DeviceRemovalUnavailable : Exception("The device could not be removed. Nothing was sent.")
internal class DeviceRemovalCancelled : DeviceRemovalUnavailable()
