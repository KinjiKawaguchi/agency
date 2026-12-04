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
@org.junit.Ignore("#1857: show the signed org and team in the prompt")
class MessagePromptScopeCriteriaTest {
    @Before fun setup() { Dispatchers.setMain(UnconfinedTestDispatcher()); CapturedBiometricPrompt.failStart = false }
    @After fun reset() { Dispatchers.resetMain() }

    @Test fun sameRecipientIsDistinguishedByTheFrozenSignedOrgAndTeamInBothLanguages() = runTest {
        for (language in listOf("en", "ja")) {
            val subtitles = mutableSetOf<CharSequence>()
            for ((org, team) in listOf("acme" to "app", "acme" to "site", "other" to "app", "other" to "site")) {
                val f = MessageSigningFixture()
                val words = TalkWords.forLanguage(language)
                val inbox = InboxWords.forLanguage(language)
                val auth = AndroidMessageAuthentication(RuntimeEnvironment.getApplication(), words, inbox)
                val conversation = f.scope.conversation.copy(org = org, team = team)
                val context = f.message.context.copy(org = org)
                f.signing.current = context
                var message = f.message.copy(context = context, submission = f.message.submission.copy(
                    label = "Display name", scope = f.scope.copy(conversation = conversation)))
                val pending = async { MessageSigner(f.signing.keys, auth) { f.signing.current }.sign(message) }
                runCurrent()
                val call = CapturedBiometricPrompt.last
                message = message.copy(submission = message.submission.copy(text = "new text",
                    scope = f.scope.copy(conversation = conversation.copy(team = "edited"))))
                call.succeed(call.crypto)
                val body = Json.parseToJsonElement(pending.await()).jsonObject.getValue("body").jsonObject
                assertEquals(org, body.getValue("org").jsonPrimitive.content)
                assertEquals(team, body.getValue("team").jsonPrimitive.content)
                assertEquals("$org / $team", call.prompt.subtitle)
                assertEquals(words.text("composer.field", "label" to body.getValue("to").jsonPrimitive.content), call.prompt.title)
                assertEquals(body.getValue("text").jsonPrimitive.content, call.prompt.description)
                assertEquals(inbox.text("confirm.cancel"), call.prompt.negativeButtonText)
                subtitles.add(requireNotNull(call.prompt.subtitle))
            }
            assertEquals(4, subtitles.size)
        }
    }
}
