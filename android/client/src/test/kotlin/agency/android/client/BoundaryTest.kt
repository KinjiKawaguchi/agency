package agency.android.client

import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

class BoundaryTest {
    @Test fun releaseHeadersStayWithinTheDocumentedGrammar() {
        assertEquals("android/1.2.3 (18446744073709551615)", AppRelease("1.2.3", ULong.MAX_VALUE.toString()).header)
        expectFailure(Failure.INVALID_INPUT) { AppRelease("1.2", "1") }
        expectFailure(Failure.INVALID_INPUT) { AppRelease("1.2.3\r\n", "1") }
        expectFailure(Failure.INVALID_INPUT) { AppRelease("1.2.3", "18446744073709551616") }
        expectFailure(Failure.INVALID_INPUT) { AppRelease("1.2.3", "0".repeat(100)) }
    }

    @Test fun originsNeverCarryCredentialsOrRemoteCleartext() {
        assertEquals("https://node.example", NodeAddress.parse("https://NODE.example:443/").origin)
        assertEquals("http://127.0.0.1:4711", NodeAddress.parse("http://127.0.0.1:4711").origin)
        assertEquals("http://[::1]:4711", NodeAddress.parse("http://[::1]:4711").origin)
        for (bad in listOf("", "node.example", "ftp://node.example", "http://node.example",
            "http://localhost", "http://node.local", "http://127.0.0.1.evil.example",
            "https://user:pass@node.example", "https://node.example/api", "https://node.example?q=1",
            "https://node.example#fragment", "https://node.example:0", "https://node.example:65536")) {
            expectFailure(Failure.INVALID_ADDRESS) { NodeAddress.parse(bad) }
        }
    }

    @Test fun pathIdsCannotChangeTheRoute() {
        assertEquals("acme-1", pathId("acme-1"))
        for (bad in listOf("..", ".", "a/b", "%2f", "A", "a_b", "-acme", "a".repeat(41))) {
            expectFailure(Failure.INVALID_INPUT) { pathId(bad) }
        }
    }

    @Test fun compatibilityFloorsAndEveryRequestHeaderAreChecked() {
        decode<About>(about).check(release)
        val current = decode<About>(about)
        expectFailure(Failure.UPDATE_NODE) { current.copy(contracts = Contracts(ClientApiRange(0, 0))).check(release) }
        expectFailure(Failure.UPDATE_APP) { current.copy(contracts = Contracts(ClientApiRange(2, 2))).check(release) }
        expectFailure(Failure.UPDATE_APP) { current.copy(oldestApp = mapOf("android" to "0.2.0")).check(release) }
        expectFailure(Failure.INVALID_RESPONSE) { current.copy(oldestApp = mapOf("android" to "new")).check(release) }
        current.copy(oldestApp = mapOf("android" to "0.0.9", "future" to "unknown")).check(release)
        val client = NodeClient(NodeTransport { path, headers, body ->
            assertEquals("/api/about", path)
            assertEquals("android/0.1.0 (1)", headers["x-agency-client"])
            assertEquals("1", headers["x-agency-client-api"])
            assertNull(body)
            NodeResponse(200, about)
        }, release)
        client.about()
    }
}
