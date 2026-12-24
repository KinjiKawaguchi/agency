package agency.android.client.held

import agency.android.client.*
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

/** The terms are read through the client's own transport, with its headers and the one path, and a node that takes no approvals is never asked. */
class HeldApprovalOverTheWireTest {
    private val handle = "q3K9vW2mXa7bC4dE6fG8hJ0kL1nP5rS7tU9wY2zA4bC"
    private val terms = """{"org":"acme","change":{"id":"$handle"}}"""

    private fun client(me: String, requests: MutableList<String>) = NodeClient(NodeTransport { path, headers, _ ->
        requests += "$path ${headers["x-agency-client-api"]}"
        NodeResponse(200, when (path) {
            "/api/me" -> me
            "/api/about" -> about
            "/api/orgs/acme/root-changes/$handle/approval" -> terms
            else -> error("Unexpected path $path")
        })
    }, release)

    @Test fun theTermsAreReadFromTheOnePathThroughTheClientsTransportAfterMeSaidTheNodeTakesApprovals() {
        val requests = mutableListOf<String>()
        val me = fixture("me-root-changes").replaceFirst("{", "{\"rootApprovals\":[],")
        val approvals = checkNotNull(client(me, requests).heldApprovals())
        assertEquals(HeldTermsResult.Read(terms), approvals.terms("acme", handle))
        assertEquals(listOf("/api/me 1", "/api/orgs/acme/root-changes/$handle/approval 1"), requests)
    }

    @Test fun aNodeThatGivesNoListAndNoNameIsNeverAskedForTerms() {
        val requests = mutableListOf<String>()
        assertNull(client(fixture("me-root-changes"), requests).heldApprovals())
        assertEquals(listOf("/api/me 1", "/api/about 1"), requests)
    }
}
