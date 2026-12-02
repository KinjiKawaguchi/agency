package agency.android.client

import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

class AdmittedTransportTest {
    @Test fun everyRequestCarriesTheCredentialAndPreservesWriteHeadersAndRedirectOutcome() {
        var calls = 0
        val transport = AdmittedTransport(NodeTransport { path, headers, body ->
            calls++
            assertEquals("/api/fixture", path)
            assertEquals(mapOf("cf-access-token" to "fixture.credential", "x-agency-write-token" to "fixture.write"), headers)
            assertEquals("{}", body)
            NodeResponse(302, "")
        }, "fixture.credential")
        assertEquals(302, transport.exchange("/api/fixture", mapOf("x-agency-write-token" to "fixture.write"), "{}").status)
        assertEquals(1, calls)
        assertFalse(transport.toString().contains("fixture.credential"))
    }

    @Test fun malformedHeadersAndCleartextDestinationsAreRefusedBeforeIo() {
        for (token in listOf("", "a b", "a\rb", "a\nb", "é", "\u007f", "a".repeat(16385))) {
            assertThrows(NodeFailure::class.java) { AdmittedTransport(NodeTransport { _, _, _ -> error("No I/O") }, token) }
        }
        assertThrows(NodeFailure::class.java) {
            NodeClient.admitted(NodeAddress.parse("http://127.0.0.1:4700"), release, "fixture")
        }
        assertNotNull(NodeClient.admitted(NodeAddress.parse("https://example.test"), release, "fixture"))
    }
}
