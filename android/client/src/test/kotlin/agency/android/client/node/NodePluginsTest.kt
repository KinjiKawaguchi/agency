package agency.android.client.node

import agency.android.client.fixture
import agency.android.client.organization.plugins.PluginListRead
import org.junit.Assert.*
import org.junit.Test

/** The plugins the node can run: asked once of the owner, a guest and a node that refuses the owner's route or has none have nothing to give and are not asked again, and a redirect is a sign-in end. */
class NodePluginsTest {
    private val release = AppRelease("1.0.0", "1")
    private val one = """{"plugins":[{"id":"p","label":"Maintenance","reads":"alerts","isOn":true,"settings":[],"rules":[],"attachedTo":[]}]}"""
    private val asked = mutableListOf<String>()
    private fun me(guest: Boolean): String {
        val base = fixture("me")
        return if (guest) base.trimEnd().removeSuffix("}") + ""","guest":null}""" else base
    }
    private fun client(status: Int, body: String, guest: Boolean = false) = NodeClient(NodeTransport { path, _, _ ->
        asked += path
        if (path == "/api/me") NodeResponse(200, me(guest)) else NodeResponse(status, body)
    }, release)
    private fun failure(status: Int, body: String = "") = try { client(status, body).plugins(); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun theListIsAskedOfTheOwnerAndRead() {
        val read = client(200, one).plugins()
        assertEquals(listOf("/api/me", "/api/plugins"), asked)
        assertEquals(listOf("p"), (read as PluginListRead.Ready).plugins.map { it.id })
    }

    @Test fun aGuestIsNotAskedAndAnyoneTheNodeRefusesOrANodeWithoutTheRouteHasNoneToGive() {
        assertEquals(PluginListRead.Denied, client(200, one, guest = true).plugins())
        assertEquals("a guest is not asked for the list", listOf("/api/me"), asked)
        for (status in listOf(403, 404)) {
            asked.clear()
            assertEquals(status.toString(), PluginListRead.Denied, client(status, "").plugins())
            assertEquals(listOf("/api/me", "/api/plugins"), asked)
        }
    }

    @Test fun aRefusalIsRememberedForTheClientAndNothingIsAskedAgain() {
        for (status in listOf(403, 404)) {
            asked.clear()
            val client = client(status, "")
            assertEquals(PluginListRead.Denied, client.plugins())
            val before = asked.size
            assertEquals(PluginListRead.Denied, client.plugins())
            assertEquals("$status is not asked again", before, asked.size)
        }
        asked.clear()
        val guest = client(200, one, guest = true)
        guest.plugins(); guest.plugins()
        assertEquals(listOf("/api/me"), asked)
    }

    @Test fun aRedirectASignInPageAndAnyOtherStatusAreNotThat() {
        for (status in listOf(301, 302, 401)) assertEquals(status.toString(), Failure.NOT_ADMITTED, failure(status))
        for (status in listOf(400, 429, 500)) assertEquals(status.toString(), Failure.REJECTED, failure(status))
        for (bad in listOf("null", "{}", "[]", "{", """{"plugins":null}""")) assertEquals(bad, Failure.INVALID_RESPONSE, failure(200, bad))
    }
}
