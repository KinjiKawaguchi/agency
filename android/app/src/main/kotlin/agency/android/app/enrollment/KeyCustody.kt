package agency.android.app.enrollment

import android.security.keystore.KeyProperties

/** Actual KeyInfo results, not the requested builder settings. */
internal data class KeyPolicy(
    val securityLevel: Int, val origin: Int, val size: Int, val purposes: Int,
    val digests: Set<String>, val authenticationRequired: Boolean, val authenticationSeconds: Int,
    val authenticationTypes: Int, val authenticationInHardware: Boolean, val onBody: Boolean,
    val invalidatedByBiometricEnrollment: Boolean,
) {
    fun requireHardware() {
        val hardware = securityLevel in setOf(KeyProperties.SECURITY_LEVEL_TRUSTED_ENVIRONMENT,
            KeyProperties.SECURITY_LEVEL_STRONGBOX, KeyProperties.SECURITY_LEVEL_UNKNOWN_SECURE)
        val signingKey = origin == KeyProperties.ORIGIN_GENERATED && size == 256 &&
            purposes == KeyProperties.PURPOSE_SIGN && digests == setOf(KeyProperties.DIGEST_SHA256)
        // KeyStore2 reports an absent timeout as zero; the legacy representation is -1.
        val perUse = authenticationRequired && authenticationSeconds in setOf(-1, 0) &&
            authenticationTypes == KeyProperties.AUTH_BIOMETRIC_STRONG && authenticationInHardware && !onBody &&
            invalidatedByBiometricEnrollment
        if (!hardware || !signingKey || !perUse) throw KeyUnavailable()
    }
}

/** Fixed text: platform exceptions may contain aliases or other identifying data. */
internal class KeyUnavailable : Exception("A hardware device key with per-use authentication is unavailable.")
