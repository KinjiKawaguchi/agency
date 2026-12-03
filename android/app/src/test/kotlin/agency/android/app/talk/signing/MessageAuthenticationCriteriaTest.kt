package agency.android.app.talk.signing

import agency.android.app.signing.CapturedBiometricPrompt
import agency.android.inbox.InboxWords
import agency.android.talk.TalkWords
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import java.security.Signature
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Before
import org.junit.After
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], shadows = [CapturedBiometricPrompt::class])
@org.junit.Ignore("#1857: message signing criteria")
class MessageAuthenticationCriteriaTest {
    @Before fun setup() { Dispatchers.setMain(UnconfinedTestDispatcher()); CapturedBiometricPrompt.failStart = false }
    @After fun reset() { Dispatchers.resetMain() }
    private fun authentication(language: String) = AndroidMessageAuthentication(RuntimeEnvironment.getApplication(),
        TalkWords.forLanguage(language), InboxWords.forLanguage(language))

    @Test fun promptReusesTheRecipientWordsAndShowsTheWholeFrozenMessageInBothLanguages() = runTest {
        for (language in listOf("en", "ja")) {
            val f = MessageSigningFixture()
            val text = "x".repeat(3995) + "\n END"
            var message = f.message.copy(submission = f.message.submission.copy(text = text))
            val signer = MessageSigner(f.signing.keys, authentication(language)) { f.signing.current }
            val pending = async { signer.sign(message) }
            runCurrent()
            val call = CapturedBiometricPrompt.last
            message = message.copy(submission = message.submission.copy(label = "Another", text = "new"))
            assertEquals(TalkWords.forLanguage(language).text("composer.field", "label" to "Research agent"), call.prompt.title)
            assertEquals(text, call.prompt.description)
            assertEquals(InboxWords.forLanguage(language).text("confirm.cancel"), call.prompt.negativeButtonText)
            assertEquals(BIOMETRIC_STRONG, call.prompt.allowedAuthenticators)
            assertTrue(call.prompt.isConfirmationRequired)
            call.callback.onAuthenticationFailed()
            assertFalse(pending.isCompleted)
            call.succeed(call.crypto)
            val document = Json.parseToJsonElement(pending.await()).jsonObject
            assertEquals(text, document.getValue("body").jsonObject.getValue("text").jsonPrimitive.content)
            call.succeed(call.crypto)
            call.callback.onAuthenticationError(1, "private platform details")
            assertFalse(call.cancellation.isCanceled)
        }
    }

    @Test fun cancellationStopsThePromptAndIgnoresLateSuccess() = runTest {
        val auth = authentication("en")
        val signature = Signature.getInstance("SHA256withECDSA")
        val pending = async { auth.authenticate(signature, MessageConfirmation("Agent", "text")) }
        runCurrent()
        val call = CapturedBiometricPrompt.last
        assertSame(signature, call.crypto.signature)
        pending.cancelAndJoin()
        assertTrue(call.cancellation.isCanceled)
        call.succeed(call.crypto)
        assertTrue(pending.isCancelled)
    }

    @Test fun credentialsAndUserCancellationAndPlatformErrorsProduceNoMessage() = runTest {
        for (kind in listOf("credential", "cancel", "error", "missing", "throws")) {
            val auth = authentication("en")
            CapturedBiometricPrompt.failStart = kind == "throws"
            val pending = async { runCatching { auth.authenticate(Signature.getInstance("SHA256withECDSA"), MessageConfirmation("Agent", "text")) } }
            runCurrent()
            val call = CapturedBiometricPrompt.last
            when (kind) {
                "credential" -> call.succeed(call.crypto, BiometricPrompt.AUTHENTICATION_RESULT_TYPE_DEVICE_CREDENTIAL)
                "cancel" -> call.callback.onAuthenticationError(BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED, "private")
                "error" -> call.callback.onAuthenticationError(1, "private")
                "missing" -> call.succeed(null)
            }
            if (kind == "missing") assertNull(pending.await().getOrThrow())
            else {
                val failure = pending.await().exceptionOrNull()
                assertTrue(failure is MessageSigningUnavailable)
                assertEquals(kind == "cancel", failure is MessageSigningCancelled)
                assertEquals("The message could not be signed. Nothing was sent.", failure?.message)
                assertNull(failure?.cause)
                assertTrue(call.cancellation.isCanceled)
            }
        }
    }
}
