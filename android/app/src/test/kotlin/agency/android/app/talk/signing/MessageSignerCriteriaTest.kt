package agency.android.app.talk.signing

import agency.android.app.enrollment.CheckedDeviceKey
import agency.android.app.signing.*
import java.security.Signature
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test
import uniffi.agency_client_protocol.prepareMessage

@OptIn(ExperimentalCoroutinesApi::class)
@org.junit.Ignore("#1857: message signing criteria")
class MessageSignerCriteriaTest {
    @Test fun promptAndDocumentKeepTheFrozenRecipientTextAndReplyWhenTheEditorChanges() = runTest {
        val fixture = MessageSigningFixture()
        for (reply in listOf(null, "reply-1")) {
            var selected = fixture.message.copy(inReplyTo = reply)
            val original = selected
            val ready = CompletableDeferred<Signature>()
            val release = CompletableDeferred<Signature>()
            val signer = fixture.signer { signature, copy ->
                assertEquals(original.submission.label, copy.label)
                assertEquals(original.submission.text, copy.text)
                ready.complete(signature)
                release.await()
            }
            val pending = async { signer.sign(selected) }
            val operation = ready.await()
            selected = selected.copy(submission = selected.submission.copy(label = "Other", text = "changed",
                scope = selected.submission.scope.copy(conversation = selected.submission.scope.conversation.copy(talkWith = "other"))))
            release.complete(operation)
            val signed = Json.parseToJsonElement(pending.await()).jsonObject
            val body = signed.getValue("body").jsonObject
            assertEquals(setOf("body", "signature", "signer"), signed.keys)
            assertEquals("approved-android", signed.getValue("signer").jsonPrimitive.content)
            assertEquals("worker-7", body.getValue("to").jsonPrimitive.content)
            assertEquals(original.submission.text, body.getValue("text").jsonPrimitive.content)
            assertEquals("alice", body.getValue("account").jsonPrimitive.content)
            assertEquals(original.id, body.getValue("id").jsonPrimitive.content)
            assertEquals(original.at, body.getValue("at").jsonPrimitive.content)
            assertEquals(reply, body["inReplyTo"]?.jsonPrimitive?.content)
            prepareMessage(body.toString(), original.context.deviceId, original.context.publicKey).use {
                assertArrayEquals("agency/v1/message\n$body".encodeToByteArray(), it.signingText())
                assertEquals(signed.toString(), it.completed(signed.getValue("signature").jsonPrimitive.content))
            }
        }
    }

    @Test fun malformedOrMismatchedScopeNeverOpensAuthentication() = runTest {
        val f = MessageSigningFixture()
        f.signer().sign(f.message)
        val m = f.message
        val s = m.submission
        val scope = s.scope
        val invalid = listOf(m.copy(id = "bad"), m.copy(at = "bad"), m.copy(inReplyTo = "../bad"),
            m.copy(submission = s.copy(scope = scope.copy(home = "http://127.0.0.1:4701"))),
            m.copy(submission = s.copy(scope = scope.copy(account = "bob"))),
            m.copy(submission = s.copy(scope = scope.copy(conversation = scope.conversation.copy(org = "other")))),
            m.copy(submission = s.copy(scope = scope.copy(conversation = scope.conversation.copy(talkWith = "../bad")))),
            m.copy(submission = s.copy(text = "x".repeat(4001))), m.copy(submission = s.copy(text = " \n")),
            m.copy(submission = s.copy(text = "a\rB")), m.copy(submission = s.copy(text = "a\ud800")))
        for (input in invalid) refused { f.signer { _, _ -> throw AssertionError("Malformed message prompted") }.sign(input) }
    }

    @Test fun changedConnectionAccountOrgOrDeviceIsRefusedBeforeAndAfterAuthentication() = runTest {
        val f = MessageSigningFixture()
        f.signer().sign(f.message)
        val original = f.signing.context
        val changes = listOf(null, original.copy(session = "new-session"), original.copy(org = "other"),
            original.copy(scope = original.scope.copy(account = "bob")),
            original.copy(scope = original.scope.copy(origin = "http://127.0.0.1:4701")),
            original.copy(deviceId = "other"), original.copy(publicKey = SigningFixture().publicKey))
        for (changed in changes) {
            f.signing.current = original
            refused { f.signer { signature, _ -> f.signing.current = changed; signature }.sign(f.message) }
            refused { f.signer { _, _ -> throw AssertionError("Old connection prompted") }.sign(f.message) }
        }
    }

    @Test fun theExistingKeyIsCheckedBeforeAndAfterThePromptWithoutCreatingOne() = runTest {
        val changes: List<(SigningFixture) -> Unit> = listOf({ it.recorded = null }, { it.recorded = "" },
            { it.recorded = SigningFixture().publicKey }, { it.entry = SigningFixture().entry }, { it.unavailable = true })
        for (change in changes) {
            val f = MessageSigningFixture()
            f.signer().sign(f.message)
            refused { f.signer { signature, _ -> change(f.signing); signature }.sign(f.message) }
            refused { f.signer { _, _ -> throw AssertionError("Missing or changed key prompted") }.sign(f.message) }
        }
    }

    @Test fun aDifferentCryptoOperationOrWrongPrivateKeyCannotComplete() = runTest {
        val f = MessageSigningFixture()
        f.signer().sign(f.message)
        refused { f.signer { _, _ -> null }.sign(f.message) }
        refused { f.signer { _, _ -> Signature.getInstance("SHA256withECDSA").apply { initSign(f.signing.pair.private) } }.sign(f.message) }
        refused { f.signer { signature, _ -> signature.initVerify(f.signing.pair.public); signature }.sign(f.message) }
        f.signing.entry = CheckedDeviceKey(SigningFixture().pair.private, f.signing.publicKey)
        refused { f.signer().sign(f.message) }
    }

    @Test fun cancellationAndLateAuthenticationNeverReturnADocument() = runTest {
        val f = MessageSigningFixture()
        f.signer().sign(f.message)
        val release = CompletableDeferred<Signature>()
        val pending = async { f.signer { _, _ -> release.await() }.sign(f.message) }
        runCurrent()
        pending.cancelAndJoin()
        assertTrue(pending.isCancelled)
        var document: String? = null
        val late = launch { document = f.signer { signature, _ -> currentCoroutineContext().cancel(); signature }.sign(f.message) }
        late.join()
        assertTrue(late.isCancelled)
        assertNull(document)
        val cancelled = runCatching { f.signer { _, _ -> throw MessageSigningCancelled() }.sign(f.message) }
        assertTrue(cancelled.exceptionOrNull() is MessageSigningCancelled)
    }

    @Test fun theFinalContextAndKeyCheckRejectsChangesDuringCompletion() = runTest {
        val f = MessageSigningFixture()
        f.signer().sign(f.message)
        var checks = 0
        val changing = object : DecisionKeys by f.signing.keys {
            override fun check(context: SigningContext) {
                checks++
                if (checks == 2) f.signing.current = context.copy(session = "new-session")
                f.signing.keys.check(context)
            }
        }
        refused { MessageSigner(changing, MessageAuthentication { signature, _ -> signature }) { f.signing.current }.sign(f.message) }
        f.signing.current = f.signing.context
        checks = 0
        val removed = object : DecisionKeys by f.signing.keys {
            override fun check(context: SigningContext) {
                checks++
                if (checks == 2) f.signing.recorded = null
                f.signing.keys.check(context)
            }
        }
        refused { MessageSigner(removed, MessageAuthentication { signature, _ -> signature }) { f.signing.current }.sign(f.message) }
    }

    @Test fun platformFailuresNeverExposeInputOrPlatformDetails() = runTest {
        val f = MessageSigningFixture()
        f.signer().sign(f.message)
        refused { f.signer { _, _ -> throw IllegalStateException("private prompt contents") }.sign(f.message) }
        refused { f.signer { _, _ -> throw UnsatisfiedLinkError("private native path") }.sign(f.message) }
        assertEquals("MessageToSign", f.message.toString())
    }

    private suspend fun refused(block: suspend () -> String) {
        val failure = runCatching { block() }.exceptionOrNull()
        assertTrue(failure is MessageSigningUnavailable)
        assertEquals("The message could not be signed. Nothing was sent.", failure?.message)
        assertNull(failure?.cause)
    }
}
