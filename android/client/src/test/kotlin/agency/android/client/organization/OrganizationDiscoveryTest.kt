package agency.android.client.organization

import agency.android.client.*
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class OrganizationDiscoveryTest {
    @Test fun readerKeepsTheWireAccountAndGuestIdentity() {
        for (guest in listOf(false, true)) {
            val reader: Organizations = ChartFixture(guest = guest).client.organizations()
            assertEquals("alice", reader.account)
            assertEquals(guest, reader.isGuest)
        }
    }

    @Test fun oneBadOrganizationIdFailsDiscoveryRatherThanReturningNoOrganizations() {
        val original = Json.parseToJsonElement(fixture("me")).jsonObject
        val orgs = original.getValue("orgs").jsonArray
        val invalid = JsonObject(orgs.first().jsonObject + ("id" to JsonPrimitive("../other")))
        val me = JsonObject(original + ("orgs" to JsonArray(orgs + invalid))).toString()
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, _ ->
            calls.add(path)
            NodeResponse(200, if (path == "/api/about") about.replace("deviceCustody", "orgChart") else me)
        }, release)
        try { client.organizations(); fail("Discovery must fail for the whole list") }
        catch (failure: NodeFailure) { assertEquals(Failure.INVALID_INPUT, failure.reason) }
        assertEquals(listOf("/api/about", "/api/me"), calls)
    }
}
