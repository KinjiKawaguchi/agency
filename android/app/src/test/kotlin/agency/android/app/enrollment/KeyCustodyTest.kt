package agency.android.app.enrollment

import android.security.keystore.KeyProperties.*
import org.junit.Assert.*
import org.junit.Test

class KeyCustodyTest {
    private val hardware = KeyPolicy(SECURITY_LEVEL_TRUSTED_ENVIRONMENT, ORIGIN_GENERATED, 256,
        PURPOSE_SIGN, setOf(DIGEST_SHA256), true, 0, AUTH_BIOMETRIC_STRONG, true, false, true)

    @Test fun acceptsExplicitHardwareLevelsWithAuthenticationForEveryUse() {
        for (level in listOf(SECURITY_LEVEL_TRUSTED_ENVIRONMENT, SECURITY_LEVEL_STRONGBOX, SECURITY_LEVEL_UNKNOWN_SECURE)) {
            for (duration in listOf(-1, 0)) hardware.copy(securityLevel = level, authenticationSeconds = duration).requireHardware()
        }
    }

    @Test fun refusesSoftwareUnknownAndFutureSecurityLevels() {
        for (level in listOf(SECURITY_LEVEL_SOFTWARE, SECURITY_LEVEL_UNKNOWN, -9, 12)) {
            assertThrows(KeyUnavailable::class.java) { hardware.copy(securityLevel = level).requireHardware() }
        }
    }

    @Test fun refusesReusableMissingWeakerAndUnenforcedAuthentication() {
        val policies = listOf(hardware.copy(authenticationRequired = false), hardware.copy(authenticationSeconds = 1),
            hardware.copy(authenticationSeconds = 120), hardware.copy(authenticationSeconds = -2),
            hardware.copy(authenticationTypes = AUTH_DEVICE_CREDENTIAL), hardware.copy(authenticationTypes = 0),
            hardware.copy(authenticationTypes = AUTH_BIOMETRIC_STRONG or AUTH_DEVICE_CREDENTIAL),
            hardware.copy(authenticationInHardware = false), hardware.copy(onBody = true))
        policies.forEach { assertThrows(KeyUnavailable::class.java, it::requireHardware) }
    }

    @Test fun refusesImportedWrongSizedOrLessRestrictedKeys() {
        val policies = listOf(hardware.copy(origin = ORIGIN_IMPORTED), hardware.copy(size = 384),
            hardware.copy(purposes = PURPOSE_SIGN or PURPOSE_VERIFY), hardware.copy(purposes = 0),
            hardware.copy(digests = setOf(DIGEST_SHA256, DIGEST_NONE)), hardware.copy(digests = emptySet()))
        policies.forEach { assertThrows(KeyUnavailable::class.java, it::requireHardware) }
    }

    @Test fun refusesKeysThatSurviveBiometricEnrollment() {
        assertThrows(KeyUnavailable::class.java) {
            hardware.copy(invalidatedByBiometricEnrollment = false).requireHardware()
        }
    }
}
