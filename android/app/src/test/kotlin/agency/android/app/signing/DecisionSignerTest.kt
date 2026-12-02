package agency.android.app.signing

import agency.android.app.enrollment.CheckedDeviceKey
import agency.android.client.inbox.AnswerWith
import java.security.Signature
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DecisionSignerTest {
    @Test fun signsTheFrozenExactRustBytesForAnswerAndJudgeWithoutPrehashing() = runTest {
        val fixture = SigningFixture()
        for (kind in listOf("answer", "judge")) {
            val response = fixture.decision.response.copy(answerWith = AnswerWith(kind, "board#27"))
            var selected = fixture.decision.copy(response = response, item = fixture.item.copy(request = fixture.item.request.copy(answerWith = response.answerWith)))
            val expected = selected
            val waiting = CompletableDeferred<Signature>()
            val authenticated = CompletableDeferred<Signature>()
            val signer = fixture.signer { signature -> waiting.complete(signature); authenticated.await() }
            val result = async { signer.sign(selected) }
            val signature = waiting.await()
            selected = selected.copy(response = response.copy(text = "Rewritten", choice = "no"), id = "cd".repeat(16))
            assertFalse(result.isCompleted)
            authenticated.complete(signature)
            val document = result.await()
            val signed = Json.parseToJsonElement(document).jsonObject
            assertEquals("approved-android", signed.getValue("signer").jsonPrimitive.content)
            val body = signed.getValue("body").jsonObject
            assertEquals(expected.id, body.getValue("id").jsonPrimitive.content)
            assertEquals(expected.at, body.getValue("at").jsonPrimitive.content)
            assertEquals("alice", body.getValue("account").jsonPrimitive.content)
            assertEquals("acme", body.getValue("org").jsonPrimitive.content)
            assertEquals("app", body.getValue("team").jsonPrimitive.content)
            assertEquals("board#27", body.getValue("target").jsonPrimitive.content)
            assertEquals(kind, body.getValue("kind").jsonPrimitive.content)
            assertEquals(buildJsonObject { put("text", "Yes"); put("choice", "yes") }, body.getValue("payload"))
            prepareDecision(expected).use { prepared ->
                val exact = "agency/v1/envelope\n${body}".toByteArray()
                assertArrayEquals(exact, prepared.signingText())
                assertEquals(document, prepared.completed(signed.getValue("signature").jsonPrimitive.content))
            }
        }
    }

    @Test fun missingOrDifferentCryptoObjectCannotCompleteEvenWithTheSameKey() = runTest {
        for (missing in listOf(true, false)) {
            val fixture = SigningFixture()
            val signer = fixture.signer {
                if (missing) null else Signature.getInstance("SHA256withECDSA").apply { initSign(fixture.pair.private) }
            }
            refused { signer.sign(fixture.decision) }
        }
    }

    @Test fun changedSessionScopeSignerOrPublicIdentityCannotComplete() = runTest {
        val fixture = SigningFixture()
        val context = fixture.context
        val changes = listOf(null, context.copy(session = "session-2"), context.copy(org = "other"), context.copy(deviceId = "other-device"),
            context.copy(publicKey = SigningFixture().publicKey),
            context.copy(scope = context.scope.copy(account = "bob")),
            context.copy(scope = context.scope.copy(origin = "http://127.0.0.1:4701")))
        for (changed in changes) {
            fixture.current = context
            refused { fixture.signer { fixture.current = changed; it }.sign(fixture.decision) }
            refused { fixture.signer { throw AssertionError("Prompt opened after scope changed") }.sign(fixture.decision) }
        }
    }

    @Test fun missingReservedReplacedOrUnavailableKeysNeverReachThePrompt() = runTest {
        for (record in listOf(null, "", SigningFixture().publicKey)) {
            val fixture = SigningFixture().apply { recorded = record }
            refused { fixture.signer { throw AssertionError("Prompt opened without the recorded key") }.sign(fixture.decision) }
        }
        val changedIdentity = SigningFixture()
        val replacement = SigningFixture().entry
        changedIdentity.entry = replacement
        changedIdentity.recorded = replacement.publicKey
        refused { changedIdentity.signer { throw AssertionError("Prompt opened for a different recorded identity") }
            .sign(changedIdentity.decision) }
        val fixture = SigningFixture()
        fixture.entry = SigningFixture().entry
        refused { fixture.signer { throw AssertionError("Prompt opened for a replaced key") }.sign(fixture.decision) }
        fixture.entry = CheckedDeviceKey(fixture.pair.private, fixture.publicKey)
        fixture.unavailable = true
        refused { fixture.signer { throw AssertionError("Prompt opened for an unavailable key") }.sign(fixture.decision) }
    }

    @Test fun keyAndJournalAreCheckedAgainAfterAuthentication() = runTest {
        val changes: List<(SigningFixture) -> Unit> = listOf(
            { it.recorded = null }, { it.recorded = "" }, { it.recorded = SigningFixture().publicKey },
            { it.entry = SigningFixture().entry }, { it.unavailable = true },
        )
        for (change in changes) {
            val fixture = SigningFixture()
            refused { fixture.signer { change(fixture); it }.sign(fixture.decision) }
        }
    }

    @Test fun contextAndKeyAreCheckedBeforeReturningTheCompletedDocument() = runTest {
        val fixture = SigningFixture()
        val changingContext = object : DecisionKeys by fixture.keys {
            override fun check(context: SigningContext) {
                fixture.keys.check(context)
                fixture.current = context.copy(session = "reconnected")
            }
        }
        refused { DecisionSigner(changingContext, DecisionAuthentication { signature, _ -> signature }) { fixture.current }.sign(fixture.decision) }
        fixture.current = fixture.context
        var reads = 0
        val signer = DecisionSigner(fixture.keys, DecisionAuthentication { signature, _ -> signature }) {
            reads++
            if (reads == 3) fixture.recorded = null
            fixture.current
        }
        refused { signer.sign(fixture.decision) }
    }

    @Test fun cancellationAndSigningOrRustVerificationFailureReturnNoDocument() = runTest {
        val fixture = SigningFixture()
        val auth = CompletableDeferred<Signature>()
        val result = async { fixture.signer { auth.await() }.sign(fixture.decision) }
        runCurrent()
        result.cancel()
        try { result.await(); fail("Cancellation completed a decision") } catch (_: CancellationException) { }
        refused { fixture.signer { throw IllegalStateException("Sensitive platform details") }.sign(fixture.decision) }
        // Reinitializing invalidates the authorized operation; Signature.sign must fail.
        refused { fixture.signer { it.initVerify(fixture.pair.public); it }.sign(fixture.decision) }
        // A certificate/private-key mismatch must be caught by Rust, not merely by DER parsing.
        fixture.entry = CheckedDeviceKey(SigningFixture().pair.private, fixture.publicKey)
        refused { fixture.signer().sign(fixture.decision) }
    }

    @Test fun cancellationIsCheckedEvenIfAnAuthenticationAdapterReturnsLate() = runTest {
        val fixture = SigningFixture()
        var document: String? = null
        val job = launch {
            document = fixture.signer { signature ->
                currentCoroutineContext().cancel()
                signature
            }.sign(fixture.decision)
        }
        job.join()
        assertTrue(job.isCancelled)
        assertNull(document)
    }

    @Test fun malformedDecisionIsRejectedBeforeAuthentication() = runTest {
        val fixture = SigningFixture()
        val decision = fixture.decision
        val response = decision.response
        val invalid = listOf(decision.copy(id = "bad"), decision.copy(at = "bad"),
            decision.copy(response = response.copy(key = response.key.copy(org = "other"))),
            decision.copy(response = response.copy(answerWith = AnswerWith("prioritize", "board#1"), text = "", choice = "high")),
            decision.copy(response = response.copy(answerWith = AnswerWith("answer", "../bad"))),
            decision.copy(response = response.copy(text = "a".repeat(4001))),
            decision.copy(response = response.copy(text = "\ud800")),
            decision.copy(response = response.copy(choice = "\udc00")),
            decision.copy(response = response.copy(text = " ", choice = null)))
        for (input in invalid) refused { fixture.signer { throw AssertionError("Malformed input prompted") }.sign(input) }
        val noChoice = decision.copy(response = response.copy(choice = null, text = "\u0085😀\u0085"))
        val payload = Json.parseToJsonElement(fixture.signer().sign(noChoice)).jsonObject
            .getValue("body").jsonObject.getValue("payload").jsonObject
        assertEquals(buildJsonObject { put("text", "😀") }, payload)
    }

    private suspend fun refused(block: suspend () -> String) {
        try { block(); fail("Completed a refused decision") }
        catch (failure: DecisionSigningUnavailable) {
            assertEquals("The decision could not be signed. Nothing was sent.", failure.message)
            assertNull(failure.cause)
        }
    }
}
