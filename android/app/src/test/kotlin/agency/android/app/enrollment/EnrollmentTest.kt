package agency.android.app.enrollment

import agency.android.app.*
import agency.android.client.node.NodeFailure
import agency.android.client.pairing.*
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.interfaces.ECPublicKey
import java.security.spec.*
import java.util.Base64
import kotlinx.coroutines.test.runTest
import org.junit.Assert.*
import org.junit.Test
import uniffi.agency_client_protocol.publicKeyDetails

class EnrollmentTest {
    private val scope = KeyScope("http://127.0.0.1:4700", "alice")
    private val keys = FakeKeys()
    private val node = FakeNode()
    private val enrollment = Enrollment(keys)

    @Test fun publicPointPassesThroughTheActualRustIdentityBoundary() {
        val expected = identity()
        val bytes = Base64.getDecoder().decode(expected.publicKey.removePrefix("p256:"))
        val parameters = AlgorithmParameters.getInstance("EC").apply { init(ECGenParameterSpec("secp256r1")) }
            .getParameterSpec(ECParameterSpec::class.java)
        val point = ECPoint(java.math.BigInteger(1, bytes.copyOfRange(1, 33)), java.math.BigInteger(1, bytes.copyOfRange(33, 65)))
        val key = KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(point, parameters)) as ECPublicKey
        val details = publicKeyDetails(encodedPoint(key))
        assertEquals(expected, PairingIdentity(details.publicKey, details.deviceId, details.pairingCode))
        assertFalse(details.isEd25519)
    }

    @Test fun requestIsWaitingUntilTheSelectedOrgListsThisExactKey() = runTest {
        assertEquals(PairingStatus.NotRequested, enrollment.read(node, scope, "acme"))
        assertEquals(PairingStatus.Waiting(identity().pairingCode), enrollment.request(node, scope, "acme", "Android"))
        assertEquals(listOf(scope), keys.created)
        assertEquals(1, node.requests)
        val member = Device("owner-chosen", identity().publicKey, "Android")
        node.devices = DeviceList(listOf(OrgDevices("other", listOf(member))), emptyList())
        assertEquals(PairingStatus.NotRequested, enrollment.read(node, scope, "acme"))
        node.devices = node.devices.copy(orgs = listOf(OrgDevices("acme", listOf(member))))
        assertEquals(PairingStatus.Ready("acme", "owner-chosen"), enrollment.read(node, scope, "acme"))
    }

    @Test fun duplicateRequestIsNotPostedAndARewrittenCodeIsRefused() = runTest {
        enrollment.request(node, scope, "acme", "Android")
        enrollment.request(node, scope, "acme", "Android")
        assertEquals(1, node.requests)
        node.devices = node.devices.copy(requests = emptyList())
        node.wrongRequest = true
        try { enrollment.request(node, scope, "acme", "Android"); fail("accepted a changed code") }
        catch (_: NodeFailure) { }
    }

    @Test fun changedAccountGuestAndUnknownOrgCannotCreateOrRequestKeys() = runTest {
        val original = node.snapshot
        val accounts = listOf(original.me.copy(account = original.me.account.copy(id = "bob")),
            original.me.copy(isGuest = true), original.me.copy(orgs = emptyList()))
        for (me in accounts) {
            node.snapshot = original.copy(me = me, teams = if (me.orgs.isEmpty()) emptyList() else original.teams)
            try { enrollment.request(node, scope, "acme", "Android"); fail("accepted another scope") }
            catch (_: AccountChanged) { }
        }
        assertTrue(keys.created.isEmpty())
        assertEquals(0, node.requests)
    }

    @Test fun invalidLabelAndUnavailableHardwareDoNotSendEnrollment() = runTest {
        try { enrollment.request(node, scope, "acme", "\u200b"); fail("accepted hidden label") }
        catch (_: NodeFailure) { }
        assertEquals(0, node.reads)
        keys.fail = true
        try { enrollment.request(node, scope, "acme", "Android"); fail("accepted unavailable key") }
        catch (_: KeyUnavailable) { }
        assertEquals(0, node.requests)
    }
}
