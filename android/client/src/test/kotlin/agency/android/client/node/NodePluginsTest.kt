package agency.android.client.node

import agency.android.client.organization.plugins.PluginListRead
import org.junit.Assert.*
import org.junit.Test

/** The plugins the node can run: asked once, a node without the route has none to give, and a refusal or a redirect is not that. */
class NodePluginsTest {
    private val release = AppRelease("1.0.0", "1")
    private val one = """{"plugins":[{"id":"p","label":"Maintenance","reads":"alerts","isOn":true,"settings":[],"rules":[],"attachedTo":[]}]}"""
    private fun client(status: Int, body: String, asked: MutableList<String> = mutableListOf()) = NodeClient(NodeTransport { path, _, _ -> asked += path; NodeResponse(status, body) }, release)
    private fun failure(status: Int, body: String = "") = try { client(status, body).plugins(); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun theListIsAskedOnceAndRead() {
        val asked = mutableListOf<String>()
        val read = client(200, one, asked).plugins()
        assertEquals(listOf("/api/plugins"), asked)
        assertEquals(listOf("p"), (read as PluginListRead.Ready).plugins.map { it.id })
    }

    @Test fun aNodeWithoutTheRouteHasNoneToGiveAndNothingElseIsThat() {
        assertEquals(PluginListRead.Denied, client(404, "").plugins())
        for (status in listOf(301, 302, 401, 403)) assertEquals(status.toString(), Failure.NOT_ADMITTED, failure(status))
        for (status in listOf(400, 429, 500)) assertEquals(status.toString(), Failure.REJECTED, failure(status))
        for (bad in listOf("null", "{}", "[]", "{", """{"plugins":null}""")) assertEquals(bad, Failure.INVALID_RESPONSE, failure(200, bad))
    }
}
