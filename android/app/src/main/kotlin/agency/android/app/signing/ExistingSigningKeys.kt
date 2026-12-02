package agency.android.app.signing

import agency.android.app.enrollment.AndroidHardwareKeys
import agency.android.app.enrollment.CheckedDeviceKey
import agency.android.app.enrollment.KeyJournal
import agency.android.app.enrollment.KeyUnavailable
import agency.android.app.enrollment.PublicKeyJournal
import android.content.Context
import java.security.Signature

internal interface DecisionKeys {
    fun authorize(context: SigningContext): Signature
    fun check(context: SigningContext)
}

internal fun androidSigningKeys(context: Context): DecisionKeys = ExistingSigningKeys(
    PublicKeyJournal(context), AndroidHardwareKeys()::checkedEntry,
)

/** No creation capability: a missing journal, changed identity or unavailable key needs pairing. */
internal class ExistingSigningKeys(
    private val journal: KeyJournal,
    private val checkedEntry: (String) -> CheckedDeviceKey,
) : DecisionKeys {
    override fun authorize(context: SigningContext): Signature = Signature.getInstance("SHA256withECDSA").apply {
        initSign(existing(context).privateKey)
    }

    override fun check(context: SigningContext) { existing(context) }

    private fun existing(context: SigningContext): CheckedDeviceKey {
        val alias = context.scope.alias
        val recorded = journal.read(alias)
        if (recorded.isNullOrEmpty() || recorded != context.publicKey) throw KeyUnavailable()
        val key = checkedEntry(alias)
        if (key.publicKey != recorded) throw KeyUnavailable()
        return key
    }
}
