package agency.android.app.held

import agency.android.app.signing.DecisionKeys
import agency.android.app.signing.SigningContext
import agency.android.app.signing.SigningFixture
import java.security.Signature
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test
import uniffi.agency_client_protocol.completeHeldApproval
import uniffi.agency_client_protocol.prepareHeldApproval

/**
 * The signed approval of one held change. The keys are throwaway software keys, never a platform key store, the terms are the pinned vector's, and nothing here is sent anywhere.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class HeldApprovalSignerTest {
    private class Fixture {
        val signing = SigningFixture()
        val approval = signing.approval()
        fun signer(authentication: suspend (Signature, HeldApprovalConfirmation) -> Signature? = { signature, _ -> signature }) =
            HeldApprovalSigner(signing.keys, HeldApprovalAuthentication(authentication)) { signing.current }
    }

    @Test fun theSignedDocumentIsTheApprovalOfTheChangeSignedByThisAppsKeyAndTheLibrarysOwnBytes() = runTest {
        val f = Fixture()
        val signed = Json.parseToJsonElement(f.signer().sign(f.approval)).jsonObject
        val body = signed.getValue("body").jsonObject
        assertEquals(setOf("body", "signature", "signer"), signed.keys)
        assertEquals("approved-android", signed.getValue("signer").jsonPrimitive.content)
        assertEquals(setOf("account", "after", "afterDigest", "at", "change", "device", "ends", "handle", "once", "org", "root"), body.keys)
        assertEquals("alice", body.getValue("account").jsonPrimitive.content)
        assertEquals(2, body.getValue("after").jsonPrimitive.int)
        assertEquals(HeldTerms.AFTER_DIGEST, body.getValue("afterDigest").jsonPrimitive.content)
        assertEquals(HeldTerms.DIGEST, body.getValue("change").jsonPrimitive.content)
        assertEquals("approved-android", body.getValue("device").jsonPrimitive.content)
        assertEquals(HeldTerms.HANDLE, body.getValue("handle").jsonPrimitive.content)
        assertEquals("acme", body.getValue("org").jsonPrimitive.content)
        assertEquals(HeldTerms.ROOT, body.getValue("root").jsonPrimitive.content)
        assertEquals("2026-12-17T12:00:00Z", body.getValue("at").jsonPrimitive.content)
        assertEquals("2026-12-17T12:05:00Z", body.getValue("ends").jsonPrimitive.content)
        assertEquals("00112233445566778899aabbccddeeff", body.getValue("once").jsonPrimitive.content)
        prepareHeldApproval(HeldTerms.json(), "approved-android", f.signing.publicKey, "2026-12-17T12:00:00Z", "2026-12-17T12:05:00Z", "00112233445566778899aabbccddeeff").use {
            assertEquals(signed.toString(), completeHeldApproval(it, signed.getValue("signature").jsonPrimitive.content))
        }
    }

    @Test fun thePromptShowsTheOrgAndTheSentenceAndNothingTheNodeSaidIsSigned() = runTest {
        val f = Fixture()
        var shown: HeldApprovalConfirmation? = null
        val document = f.signer { signature, confirmation -> shown = confirmation; signature }.sign(f.approval)
        assertEquals(HeldApprovalConfirmation("Acme", "Take the target off"), shown)
        assertFalse("the node's words are not part of the signed document", document.contains("own words"))
        assertEquals("HeldApprovalToSign", f.approval.toString())
        assertEquals("HeldApprovalConfirmation", shown.toString())
    }

    @Test fun anApprovalThatDoesNotFitTheContextOrTheLibraryRefusesAndNeverOpensAuthentication() = runTest {
        val f = Fixture()
        f.signer().sign(f.approval)
        val a = f.approval
        val invalid = listOf(
            a.copy(terms = HeldTerms.json(org = "beta")), a.copy(terms = HeldTerms.json(account = "bob")), a.copy(terms = HeldTerms.json().replace("\"org\":\"acme\",\"root\"", "\"org\":\"acme\",\"extra\":1,\"root\"")),
            a.copy(terms = HeldTerms.json(kind = "future")), a.copy(terms = "{}"), a.copy(terms = ""), a.copy(terms = "not json"),
            a.copy(once = "00112233445566778899AABBCCDDEEFF"), a.copy(once = "short"), a.copy(at = "yesterday"), a.copy(ends = a.at), a.copy(ends = "2026-12-17T12:10:01Z"),
            a.copy(context = a.context.copy(org = "other")), a.copy(context = a.context.copy(publicKey = "not a key")), a.copy(context = a.context.copy(deviceId = "Bad Id")),
        )
        for (input in invalid) refused { f.signer { _, _ -> throw AssertionError("An approval that does not fit prompted") }.sign(input) }
    }

    @Test fun aChangedConnectionAccountOrgOrDeviceIsRefusedBeforeAndAfterAuthentication() = runTest {
        val f = Fixture()
        val original = f.signing.context
        val changes = listOf<SigningContext?>(null, original.copy(session = "new-session"), original.copy(scope = original.scope.copy(account = "bob")),
            original.copy(scope = original.scope.copy(origin = "http://127.0.0.1:4701")), original.copy(deviceId = "other"), original.copy(publicKey = SigningFixture().publicKey))
        for (changed in changes) {
            f.signing.current = original
            refused { f.signer { signature, _ -> f.signing.current = changed; signature }.sign(f.approval) }
            refused { f.signer { _, _ -> throw AssertionError("Old connection prompted") }.sign(f.approval) }
        }
    }

    @Test fun theExistingKeyIsCheckedBeforeAndAfterThePromptWithoutCreatingOne() = runTest {
        val changes: List<(SigningFixture) -> Unit> = listOf({ it.recorded = null }, { it.recorded = "" }, { it.recorded = SigningFixture().publicKey }, { it.entry = SigningFixture().entry }, { it.unavailable = true })
        for (change in changes) {
            val f = Fixture()
            refused { f.signer { signature, _ -> change(f.signing); signature }.sign(f.approval) }
            refused { f.signer { _, _ -> throw AssertionError("Missing or changed key prompted") }.sign(f.approval) }
        }
    }

    @Test fun aDifferentCryptoOperationOrWrongPrivateKeyCannotComplete() = runTest {
        val f = Fixture()
        refused { f.signer { _, _ -> null }.sign(f.approval) }
        refused { f.signer { _, _ -> Signature.getInstance("SHA256withECDSA").apply { initSign(f.signing.pair.private) } }.sign(f.approval) }
        refused { f.signer { signature, _ -> signature.initVerify(f.signing.pair.public); signature }.sign(f.approval) }
    }

    @Test fun cancellationAndLateAuthenticationNeverReturnADocument() = runTest {
        val f = Fixture()
        val release = CompletableDeferred<Signature>()
        val pending = async { f.signer { _, _ -> release.await() }.sign(f.approval) }
        runCurrent()
        pending.cancelAndJoin()
        assertTrue(pending.isCancelled)
        val cancelled = runCatching { f.signer { _, _ -> throw HeldApprovalCancelled() }.sign(f.approval) }
        assertTrue(cancelled.exceptionOrNull() is HeldApprovalCancelled)
        val stopped = runCatching { f.signer { _, _ -> throw CancellationException("stop") }.sign(f.approval) }
        assertTrue("a coroutine's cancellation is not turned into a failure of the approval", stopped.exceptionOrNull() is CancellationException)
    }

    @Test fun theFinalContextAndKeyCheckRejectsChangesDuringCompletion() = runTest {
        val f = Fixture()
        var checks = 0
        val changing = object : DecisionKeys by f.signing.keys {
            override fun check(context: SigningContext) {
                checks++
                if (checks == 2) f.signing.current = context.copy(session = "new-session")
                f.signing.keys.check(context)
            }
        }
        refused { HeldApprovalSigner(changing, HeldApprovalAuthentication { signature, _ -> signature }) { f.signing.current }.sign(f.approval) }
    }

    @Test fun platformFailuresNeverLeakTheirMessages() = runTest {
        val f = Fixture()
        refused { f.signer { _, _ -> throw IllegalStateException("private prompt contents") }.sign(f.approval) }
        refused { f.signer { _, _ -> throw UnsatisfiedLinkError("private native path") }.sign(f.approval) }
    }

    private suspend fun refused(block: suspend () -> String) {
        val failure = runCatching { block() }.exceptionOrNull()
        assertTrue(failure is HeldApprovalUnavailable)
        assertEquals("The change could not be approved. Nothing was sent.", failure?.message)
        assertNull(failure?.cause)
    }
}
