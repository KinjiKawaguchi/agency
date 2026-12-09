package agency.android.client.node

import org.junit.Assert.*
import org.junit.Test

/** The two paths a plugin is turned on and off on, and nothing else: the match is exact, with no prefix rule. */
class PluginSwitchPathTest {
    @Test fun thePathIsBuiltFromAnIdThatIsCheckedAsAPathPart() {
        assertEquals("/api/plugins/maintenance/on", pluginSwitchPath("maintenance", true))
        assertEquals("/api/plugins/maintenance/off", pluginSwitchPath("maintenance", false))
        for (plugin in listOf("", "..", "p/../x", "p%2Fx", "P", "p?x=1", "a/b", "p/on", " p", "p\n", "a".repeat(41)))
            assertEquals(plugin, Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { pluginSwitchPath(plugin, true) }.reason)
    }

    @Test fun onlyThoseTwoFormsMatchExactly() {
        assertTrue(isPluginSwitchPath("/api/plugins/maintenance/on"))
        assertTrue(isPluginSwitchPath("/api/plugins/maintenance/off"))
        val others = listOf("/api/plugins", "/api/plugins/", "/api/plugins/maintenance", "/api/plugins/maintenance/", "/api/plugins/maintenance/on/extra", "/api/plugins/maintenance/toggle",
            "/api/plugins/maintenance/ON", "/api/plugins/maintenance/on?x=1", "/api/plugins/maintenance/on#x", "/api/plugins/../on", "/api/plugins/../x/on", "/api/plugins/%2e%2e/on",
            "/api/plugins/a%2Fb/on", "/api/plugins//on", "/api/plugins/Maintenance/on", "//evil.example/api/plugins/p/on", "https://evil.example/api/plugins/p/on", "/api/plugins/p/on\n",
            " /api/plugins/p/on", "/api/orgs/acme/units/app/plugins/p", "/api/devices/requests", "/api/session", "/api/plugins/p/on/../off")
        for (path in others) assertFalse(path, isPluginSwitchPath(path))
    }

    @Test fun aPutOrADeleteOnThosePathsIsRefusedBeforeAnythingIsSent() {
        val transport = HttpNodeTransport(NodeAddress.parse("http://127.0.0.1:9"))
        for (path in listOf("/api/plugins/p/on", "/api/plugins/p/off")) for ((method, body) in listOf(HttpMethod.PUT to "{}", HttpMethod.DELETE to null)) {
            assertEquals("$method $path", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { transport.send(method, path, emptyMap(), body) }.reason)
        }
    }
}
