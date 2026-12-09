package agency.android.app.devices

import agency.android.app.enrollment.CheckedDeviceKey
import agency.android.app.signing.DecisionKeys
import agency.android.app.signing.SigningContext
import agency.android.app.signing.SigningFixture
import agency.android.client.pairing.OrgRemoval
import java.security.Signature
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test
import uniffi.agency_client_protocol.prepareDeviceRemoval

/**
 * The signed removal of one device from one org. The keys are throwaway software keys, never a platform key store, the document is for demo ids, and nothing here is sent anywhere: a removal
 * is permanent, so none of these tests may reach a node or an org.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class DeviceRemovalSignerTest {
    private class Fixture {
        val signing = SigningFixture()
        val removal = DeviceRemovalToSign(signing.context, OrgRemoval("acme", "d-laptop", "approved-android", isLast = false), "Laptop", "2026-12-10T09:00:00Z")
        fun signer(authentication: suspend (Signature, DeviceRemovalConfirmation) -> Signature? = { signature, _ -> signature }) =
            DeviceRemovalSigner(signing.keys, DeviceRemovalAuthentication(authentication)) { signing.current }
    }

    @Test fun theSignedDocumentIsTheChangeAskedForSignedByThisAppsKeyAndTheLibrarysOwnBytes() = runTest {
        val f = Fixture()
        val signed = Json.parseToJsonElement(f.signer().sign(f.removal)).jsonObject
        val body = signed.getValue("body").jsonObject
        assertEquals(setOf("body", "signature", "signer"), signed.keys)
        assertEquals("approved-android", signed.getValue("signer").jsonPrimitive.content)
        assertEquals(setOf("account", "at", "device", "op", "org"), body.keys)
        assertEquals("alice", body.getValue("account").jsonPrimitive.content)
        assertEquals("acme", body.getValue("org").jsonPrimitive.content)
        assertEquals("d-laptop", body.getValue("device").jsonPrimitive.content)
        assertEquals("2026-12-10T09:00:00Z", body.getValue("at").jsonPrimitive.content)
        assertEquals("remove", body.getValue("op").jsonPrimitive.content)
        prepareDeviceRemoval("acme", "alice", "d-laptop", "2026-12-10T09:00:00Z", "approved-android", f.signing.publicKey).use {
            assertEquals(signed.toString(), it.completed(signed.getValue("signature").jsonPrimitive.content))
        }
    }

    @Test fun thePromptShowsTheDeviceByItsNameAndTheOrgAndNothingTheNodeSaidIsSigned() = runTest {
        val f = Fixture()
        var shown: DeviceRemovalConfirmation? = null
        val document = f.signer { signature, confirmation -> shown = confirmation; signature }.sign(f.removal.copy(label = "Lap‮top"))
        assertEquals(DeviceRemovalConfirmation("Lap?top", "acme"), shown)
        assertFalse("the label is not part of the signed document", document.contains("Lap"))
        assertEquals("DeviceRemovalToSign", f.removal.toString())
        assertEquals("DeviceRemovalConfirmation", shown.toString())
    }

    @Test fun aRemovalThatDoesNotFitTheContextOrTheLibraryRefusesNeverOpensAuthentication() = runTest {
        val f = Fixture()
        f.signer().sign(f.removal)
        val r = f.removal
        val invalid = listOf(
            r.copy(removal = r.removal.copy(org = "other")), r.copy(removal = r.removal.copy(signerId = "another-id")), r.copy(removal = r.removal.copy(signerId = null)),
            r.copy(removal = r.removal.copy(deviceId = "Bad Id")), r.copy(removal = r.removal.copy(deviceId = "")), r.copy(at = "yesterday"), r.copy(at = ""),
            r.copy(context = r.context.copy(org = "other")), r.copy(context = r.context.copy(publicKey = "not a key")),
        )
        for (input in invalid) refused { f.signer { _, _ -> throw AssertionError("A removal that does not fit prompted") }.sign(input) }
    }

    @Test fun aChangedConnectionAccountOrgOrDeviceIsRefusedBeforeAndAfterAuthentication() = runTest {
        val f = Fixture()
        f.signer().sign(f.removal)
        val original = f.signing.context
        val changes = listOf<SigningContext?>(null, original.copy(session = "new-session"), original.copy(scope = original.scope.copy(account = "bob")),
            original.copy(scope = original.scope.copy(origin = "http://127.0.0.1:4701")), original.copy(deviceId = "other"), original.copy(publicKey = SigningFixture().publicKey))
        for (changed in changes) {
            f.signing.current = original
            refused { f.signer { signature, _ -> f.signing.current = changed; signature }.sign(f.removal) }
            refused { f.signer { _, _ -> throw AssertionError("Old connection prompted") }.sign(f.removal) }
        }
    }

    @Test fun theExistingKeyIsCheckedBeforeAndAfterThePromptWithoutCreatingOne() = runTest {
        val changes: List<(SigningFixture) -> Unit> = listOf({ it.recorded = null }, { it.recorded = "" }, { it.recorded = SigningFixture().publicKey }, { it.entry = SigningFixture().entry }, { it.unavailable = true })
        for (change in changes) {
            val f = Fixture()
            f.signer().sign(f.removal)
            refused { f.signer { signature, _ -> change(f.signing); signature }.sign(f.removal) }
            refused { f.signer { _, _ -> throw AssertionError("Missing or changed key prompted") }.sign(f.removal) }
        }
    }

    @Test fun aDifferentCryptoOperationOrWrongPrivateKeyCannotComplete() = runTest {
        val f = Fixture()
        f.signer().sign(f.removal)
        refused { f.signer { _, _ -> null }.sign(f.removal) }
        refused { f.signer { _, _ -> Signature.getInstance("SHA256withECDSA").apply { initSign(f.signing.pair.private) } }.sign(f.removal) }
        refused { f.signer { signature, _ -> signature.initVerify(f.signing.pair.public); signature }.sign(f.removal) }
        f.signing.entry = CheckedDeviceKey(SigningFixture().pair.private, f.signing.publicKey)
        refused { f.signer().sign(f.removal) }
    }

    @Test fun cancellationAndLateAuthenticationNeverReturnADocument() = runTest {
        val f = Fixture()
        val release = CompletableDeferred<Signature>()
        val pending = async { f.signer { _, _ -> release.await() }.sign(f.removal) }
        runCurrent()
        pending.cancelAndJoin()
        assertTrue(pending.isCancelled)
        var document: String? = null
        val late = launch { document = f.signer { signature, _ -> currentCoroutineContext().cancel(); signature }.sign(f.removal) }
        late.join()
        assertTrue(late.isCancelled)
        assertNull(document)
        val cancelled = runCatching { f.signer { _, _ -> throw DeviceRemovalCancelled() }.sign(f.removal) }
        assertTrue(cancelled.exceptionOrNull() is DeviceRemovalCancelled)
        val stopped = runCatching { f.signer { _, _ -> throw CancellationException("stop") }.sign(f.removal) }
        assertTrue("a coroutine's cancellation is not turned into a failure of the removal", stopped.exceptionOrNull() is CancellationException)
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
        refused { DeviceRemovalSigner(changing, DeviceRemovalAuthentication { signature, _ -> signature }) { f.signing.current }.sign(f.removal) }
        f.signing.current = f.signing.context
        checks = 0
        val removed = object : DecisionKeys by f.signing.keys {
            override fun check(context: SigningContext) {
                checks++
                if (checks == 2) f.signing.recorded = null
                f.signing.keys.check(context)
            }
        }
        refused { DeviceRemovalSigner(removed, DeviceRemovalAuthentication { signature, _ -> signature }) { f.signing.current }.sign(f.removal) }
    }

    @Test fun platformFailuresNeverExposeInputOrPlatformDetails() = runTest {
        val f = Fixture()
        refused { f.signer { _, _ -> throw IllegalStateException("private prompt contents") }.sign(f.removal) }
        refused { f.signer { _, _ -> throw UnsatisfiedLinkError("private native path") }.sign(f.removal) }
    }

    private suspend fun refused(block: suspend () -> String) {
        val failure = runCatching { block() }.exceptionOrNull()
        assertTrue(failure is DeviceRemovalUnavailable)
        assertEquals("The device could not be removed. Nothing was sent.", failure?.message)
        assertNull(failure?.cause)
    }
}
