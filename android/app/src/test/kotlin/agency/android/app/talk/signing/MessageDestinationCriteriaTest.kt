package agency.android.app.talk.signing

import agency.android.app.signing.CapturedBiometricPrompt
import agency.android.inbox.InboxWords
import agency.android.talk.TalkWords
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import kotlinx.serialization.json.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], shadows = [CapturedBiometricPrompt::class])
@org.junit.Ignore("#1857: signed-recipient prompt criteria before implementation")
class MessageDestinationCriteriaTest {
    @Before fun setup() { Dispatchers.setMain(UnconfinedTestDispatcher()); CapturedBiometricPrompt.failStart = false }
    @After fun reset() { Dispatchers.resetMain() }

    @Test fun promptNamesTheSignedRecipientEvenWhenTheDisplayLabelNamesSomeoneElse() = runTest {
        for (language in listOf("en", "ja")) {
            for (recipient in listOf("worker-7", "helper-2")) {
                val f = MessageSigningFixture()
                val words = TalkWords.forLanguage(language)
                val auth = AndroidMessageAuthentication(RuntimeEnvironment.getApplication(), words, InboxWords.forLanguage(language))
                val selected = f.message.submission
                val message = f.message.copy(submission = selected.copy(label = "Another recipient",
                    scope = selected.scope.copy(conversation = selected.scope.conversation.copy(talkWith = recipient))))
                val pending = async { MessageSigner(f.signing.keys, auth) { f.signing.current }.sign(message) }
                runCurrent()
                val call = CapturedBiometricPrompt.last
                call.succeed(call.crypto)
                val body = Json.parseToJsonElement(pending.await()).jsonObject.getValue("body").jsonObject
                assertEquals(recipient, body.getValue("to").jsonPrimitive.content)
                assertEquals(words.text("composer.field", "label" to body.getValue("to").jsonPrimitive.content), call.prompt.title)
                assertFalse(call.prompt.title.contains("Another recipient"))
                assertEquals(body.getValue("text").jsonPrimitive.content, call.prompt.description)
            }
        }
    }
}
