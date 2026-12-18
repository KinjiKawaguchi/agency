package agency.android.app.devices

import agency.android.app.signing.AuthenticationUnavailable
import agency.android.app.signing.AuthenticationWords
import agency.android.app.signing.BiometricAuthentication
import agency.android.settings.SettingsWords
import android.content.Context
import java.security.Signature

/**
 * The prompt of the system (fingerprint or face) for one signed removal, once for each org: its title says that a browser or app is being removed, its subtitle the org by its name and which
 * prompt of how many this is, and its description the device by its name and pairing code (the owner's answer to lhja). A person who cancels it ends the removal there: [DeviceRemovalCancelled],
 * which is not a failure of the key, so that the host says nothing was sent.
 */
internal class AndroidDeviceRemovalAuthentication(
    private val context: Context,
    private val words: SettingsWords = SettingsWords.forLanguage(context.resources.configuration.locales[0].language),
) : DeviceRemovalAuthentication {
    override suspend fun authenticate(signature: Signature, confirmation: DeviceRemovalConfirmation): Signature? = try {
        BiometricAuthentication(context).authenticate(signature, AuthenticationWords(
            words.text("devices.remove.authTitle"),
            words.text("devices.remove.authSubtitle", "org" to confirmation.org, "position" to confirmation.position, "total" to confirmation.total),
            words.text("devices.remove.authDescription", "label" to confirmation.label, "code" to confirmation.pairingCode),
            words.text("devices.remove.cancel"),
        ))
    } catch (failure: AuthenticationUnavailable) {
        throw if (failure.cancelled) DeviceRemovalCancelled() else DeviceRemovalUnavailable()
    }
}
