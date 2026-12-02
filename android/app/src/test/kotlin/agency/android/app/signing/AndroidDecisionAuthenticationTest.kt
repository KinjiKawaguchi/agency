package agency.android.app.signing

import agency.android.inbox.InboxWords
import kotlinx.serialization.json.*
import android.content.Context
import android.content.DialogInterface
import android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import java.security.Signature
import java.util.concurrent.Executor
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.After
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.annotation.RealObject
import org.robolectric.util.ReflectionHelpers
import org.robolectric.util.ReflectionHelpers.ClassParameter

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], shadows = [CapturedBiometricPrompt::class])
class AndroidDecisionAuthenticationTest {
    @Before fun mainDispatcher() { Dispatchers.setMain(UnconfinedTestDispatcher()) }
    @After fun resetDispatcher() { Dispatchers.resetMain() }
    private val context: Context get() = RuntimeEnvironment.getApplication()
    private fun authentication() = AndroidDecisionAuthentication(context, InboxWords.forLanguage("en"))
    private val confirmation = SigningConfirmation("Add a second agent", "Approve")
    private fun signature() = Signature.getInstance("SHA256withECDSA")

    @Test fun platformPromptRequiresStrongBiometricsAndReturnsTheSameOperationOnce() = runTest {
        val signature = signature()
        val pending = async { authentication().authenticate(signature, confirmation) }
        runCurrent()
        val call = CapturedBiometricPrompt.last
        assertSame(signature, call.crypto.signature)
        assertEquals(BIOMETRIC_STRONG, call.prompt.allowedAuthenticators)
        assertTrue(call.prompt.isConfirmationRequired)
        assertEquals("Send this?", call.prompt.title)
        assertEquals("Add a second agent", call.prompt.subtitle)
        assertEquals("You chose “Approve”.", call.prompt.description)
        assertEquals("Cancel", call.prompt.negativeButtonText)
        call.callback.onAuthenticationFailed() // A failed attempt is not a terminal platform error.
        assertFalse(pending.isCompleted)
        call.succeed(call.crypto)
        assertSame(signature, pending.await())
        call.succeed(call.crypto)
        call.callback.onAuthenticationError(1, "private platform details")
        assertFalse(call.cancellation.isCanceled)
        assertSame(signature, pending.await())
    }

    @Test fun cancellationStopsThePromptAndIgnoresLateSuccess() = runTest {
        val pending = async { authentication().authenticate(signature(), confirmation) }
        runCurrent()
        val call = CapturedBiometricPrompt.last
        pending.cancelAndJoin()
        assertTrue(call.cancellation.isCanceled)
        call.succeed(call.crypto)
        assertTrue(pending.isCancelled)
    }

    @Test fun errorsNegativeButtonAndCredentialsRefuseWithoutLeakingPlatformDetails() = runTest {
        for (reason in listOf("error", "negative", "credential")) {
            val pending = async { runCatching { authentication().authenticate(signature(), confirmation) } }
            runCurrent()
            val call = CapturedBiometricPrompt.last
            when (reason) {
                "error" -> call.callback.onAuthenticationError(1, "private platform details")
                "negative" -> {
                    val button: Any = ReflectionHelpers.getField(call.prompt, "mNegativeButtonInfo")
                    val listener: DialogInterface.OnClickListener = ReflectionHelpers.getField(button, "listener")
                    listener.onClick(null, DialogInterface.BUTTON_NEGATIVE)
                }
                else -> call.succeed(call.crypto, BiometricPrompt.AUTHENTICATION_RESULT_TYPE_DEVICE_CREDENTIAL)
            }
            val failure = pending.await().exceptionOrNull()
            assertTrue(failure is DecisionSigningUnavailable)
            assertEquals(reason == "negative", failure is DecisionSigningCancelled)
            assertEquals("The decision could not be signed. Nothing was sent.", failure?.message)
            assertTrue(call.cancellation.isCanceled)
            call.succeed(call.crypto)
            assertTrue(pending.await().isFailure)
        }
    }

    @Test fun capturedPromptAndSignedBodyKeepTheSameChoiceWhenTheSelectionChanges() = runTest {
        for (language in listOf("en", "ja")) {
            for (choice in listOf("yes", null)) {
                val fixture = SigningFixture()
                var selected = fixture.decision.copy(response = fixture.decision.response.copy(choice = choice))
                val signer = DecisionSigner(fixture.keys,
                    AndroidDecisionAuthentication(context, InboxWords.forLanguage(language))) { fixture.current }
                val pending = async { signer.sign(selected) }
                runCurrent()
                val call = CapturedBiometricPrompt.last
                selected = selected.copy(response = selected.response.copy(choice = "no"),
                    item = selected.item.copy(request = selected.item.request.copy(title = "Changed title")))
                assertEquals("Add a second agent", call.prompt.subtitle)
                val expected = if (language == "ja") {
                    if (choice == null) "コメントだけを送ります。" else "「Approve」を選びました。"
                } else if (choice == null) "Only a comment is sent." else "You chose “Approve”."
                assertEquals(expected + if (language == "ja") "\n\n補足: Yes" else "\n\nNote: Yes", call.prompt.description)
                call.succeed(call.crypto)
                val body = Json.parseToJsonElement(pending.await()).jsonObject.getValue("body").jsonObject
                assertEquals(choice, body.getValue("payload").jsonObject["choice"]?.jsonPrimitive?.content)
            }
        }
    }

    @Test fun promptIncludesTheEndOfALongFrozenComment() = runTest {
        val fixture = SigningFixture()
        val text = "x".repeat(3996) + " END"
        val signer = DecisionSigner(fixture.keys, authentication()) { fixture.current }
        val pending = async { signer.sign(fixture.decision.copy(response = fixture.decision.response.copy(text = text))) }
        runCurrent()
        val call = CapturedBiometricPrompt.last
        assertEquals("You chose “Approve”.\n\nNote: $text", call.prompt.description)
        call.succeed(call.crypto)
        val body = Json.parseToJsonElement(pending.await()).jsonObject.getValue("body").jsonObject
        assertEquals(text, body.getValue("payload").jsonObject.getValue("text").jsonPrimitive.content)
    }

    @Test fun absentCryptoObjectAndPlatformThrowCannotProduceADocument() = runTest {
        val fixture = SigningFixture()
        val signer = DecisionSigner(fixture.keys, authentication()) { fixture.current }
        val pending = async { runCatching { signer.sign(fixture.decision) } }
        runCurrent()
        CapturedBiometricPrompt.last.succeed(null)
        assertTrue(pending.await().exceptionOrNull() is DecisionSigningUnavailable)
        CapturedBiometricPrompt.failStart = true
        val failed = runCatching { signer.sign(fixture.decision) }
        assertTrue(failed.exceptionOrNull() is DecisionSigningUnavailable)
        assertTrue(CapturedBiometricPrompt.last.cancellation.isCanceled)
    }
}

/** The real builder and callback adapter run; only the hardware service invocation is captured. */
@Implements(BiometricPrompt::class)
class CapturedBiometricPrompt {
    @RealObject lateinit var prompt: BiometricPrompt
    @Implementation fun authenticate(
        crypto: BiometricPrompt.CryptoObject, cancellation: CancellationSignal,
        executor: Executor, callback: BiometricPrompt.AuthenticationCallback,
    ) {
        last = Call(prompt, crypto, cancellation, callback)
        if (failStart) throw IllegalStateException("private platform details")
    }

    data class Call(val prompt: BiometricPrompt, val crypto: BiometricPrompt.CryptoObject,
        val cancellation: CancellationSignal, val callback: BiometricPrompt.AuthenticationCallback) {
        fun succeed(crypto: BiometricPrompt.CryptoObject?, type: Int = BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC) {
            val result = ReflectionHelpers.callConstructor(BiometricPrompt.AuthenticationResult::class.java,
                ClassParameter.from(BiometricPrompt.CryptoObject::class.java, crypto),
                ClassParameter.from(Int::class.javaPrimitiveType, type))
            callback.onAuthenticationSucceeded(result)
        }
    }

    companion object {
        lateinit var last: Call
        var failStart = false
    }
}
