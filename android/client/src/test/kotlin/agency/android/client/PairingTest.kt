package agency.android.client

import agency.android.client.node.*
import agency.android.client.pairing.*
import java.util.UUID
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class PairingTest {
    private val list = decode<DeviceList>(fixture("device-list-p256"))
    private val request = list.requests.single().copy(custody = "hardware")
    private val identity = PairingIdentity(request.publicKey, request.deviceId, request.pairingCode)

    @Test fun approvalRequiresThisKeyInTheSelectedOrg() {
        assertEquals(PairingStatus.Waiting(identity.pairingCode), pairingStatus(list, "acme", identity))
        val approved = Device(identity.deviceId, identity.publicKey, "Android")
        val ready = list.copy(orgs = listOf(OrgDevices("acme", listOf(approved))))
        assertEquals(PairingStatus.Ready("acme", identity.deviceId), pairingStatus(ready, "acme", identity))
        assertEquals(PairingStatus.Waiting(identity.pairingCode), pairingStatus(ready, "other", identity))
        val otherKey = approved.copy(publicKey = list.orgs.single().devices.first().publicKey)
        val wrong = ready.copy(orgs = listOf(OrgDevices("acme", listOf(otherKey))), requests = emptyList())
        assertEquals(PairingStatus.NotRequested, pairingStatus(wrong, "acme", identity))
        val named = ready.copy(orgs = listOf(OrgDevices("acme", listOf(approved.copy(id = "laptop")))))
        assertEquals(PairingStatus.Ready("acme", "laptop"), pairingStatus(named, "acme", identity))
    }

    @Test fun mismatchedCodesKeysAndIdsAreNotDisplayed() {
        for (wrong in listOf(request.copy(pairingCode = "other"), request.copy(deviceId = "other"),
            request.copy(publicKey = "other"))) {
            expectFailure(Failure.PAIRING_MISMATCH) { wrong.check(identity) }
        }
        val wrong = list.copy(requests = listOf(request.copy(pairingCode = "other")))
        expectFailure(Failure.PAIRING_MISMATCH) { pairingStatus(wrong, "acme", identity) }
    }

    @Test fun theExactStaleTokenErrorRefreshesOnceAndKeepsTheSameBody() {
        val calls = mutableListOf<String>()
        val tokens = List(2) { UUID.randomUUID().toString() }
        var writes = 0
        var reads = 0
        val client = NodeClient(NodeTransport { path, headers, body ->
            calls.add(path)
            when (path) {
                "/api/about" -> NodeResponse(200, about)
                "/api/session" -> NodeResponse(200, """{"writeToken":"${tokens[reads++]}"}""")
                "/api/devices/requests" -> {
                    assertEquals(tokens[writes], headers["x-agency-token"])
                    assertEquals("android/0.1.0 (1)", headers["x-agency-client"])
                    assertEquals("1", headers["x-agency-client-api"])
                    val input = wireJson.parseToJsonElement(body!!).jsonObject
                    assertEquals(setOf("label", "publicKey", "custody"), input.keys)
                    assertEquals(identity.publicKey, input.getValue("publicKey").jsonPrimitive.content)
                    assertEquals("hardware", input.getValue("custody").jsonPrimitive.content)
                    if (writes++ == 0) NodeResponse(403, """{"error":"missing or wrong write token"}""")
                    else NodeResponse(200, wireJson.encodeToString(request))
                }
                else -> error("Unexpected fixture path")
            }
        }, release)
        assertEquals(request, client.requestHardwareDevice("Android", identity))
        assertEquals(2, writes)
        assertEquals(2, reads)
        assertEquals("/api/about", calls.first())
    }

    @Test fun repeatedStaleTokenAndOtherErrorsDoNotLoop() {
        for ((status, message, expectedWrites) in listOf(
            Triple(403, "missing or wrong write token", 2), Triple(403, "forbidden", 1),
            Triple(403, "missing or wrong write token extra", 1), Triple(500, "missing or wrong write token", 1),
        )) {
            var writes = 0
            val token = UUID.randomUUID().toString()
            val client = NodeClient(NodeTransport { path, _, _ ->
                when (path) {
                    "/api/about" -> NodeResponse(200, about)
                    "/api/session" -> NodeResponse(200, """{"writeToken":"$token"}""")
                    else -> { writes++; NodeResponse(status, """{"error":"$message"}""") }
                }
            }, release)
            assertThrows(NodeFailure::class.java) { client.requestHardwareDevice("Android", identity) }
            assertEquals(expectedWrites, writes)
        }
    }

    @Test fun custodyCannotSilentlyDisappear() {
        val token = UUID.randomUUID().toString()
        for (response in listOf(request.copy(custody = null), request.copy(custody = "file"),
            request.copy(deviceId = "other"))) {
            val client = NodeClient(NodeTransport { path, _, _ ->
                NodeResponse(200, when (path) {
                    "/api/about" -> about
                    "/api/session" -> """{"writeToken":"$token"}"""
                    else -> wireJson.encodeToString(response)
                })
            }, release)
            expectFailure(Failure.PAIRING_MISMATCH) { client.requestHardwareDevice("Android", identity) }
        }
        val unsupported = NodeClient(NodeTransport { path, _, _ ->
            assertEquals("/api/about", path)
            NodeResponse(200, about.replace("\"deviceCustody\"", "\"future\""))
        }, release)
        expectFailure(Failure.CUSTODY_UNSUPPORTED) { unsupported.requestHardwareDevice("Android", identity) }
    }
}
