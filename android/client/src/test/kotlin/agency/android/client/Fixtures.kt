package agency.android.client

import agency.android.client.node.*
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows

internal fun fixture(name: String): String = File(System.getProperty("agency.fixtures"), "$name.json").readText()
internal val release = AppRelease("0.1.0", "1")
internal val about = """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":["deviceCustody"]}"""

internal fun expectFailure(reason: Failure, action: () -> Unit) {
    assertEquals(reason, assertThrows(NodeFailure::class.java, action).reason)
}

internal fun fixtureClient(
    me: String = fixture("me"),
    snapshot: String = fixture("team-snapshot-local"),
    decisions: String = fixture("decision-log"),
    asked: (String) -> Unit = {},
    described: String = about,
): NodeClient = NodeClient(NodeTransport { path, _, _ ->
    asked(path)
    NodeResponse(200, when (path) {
        "/api/about" -> described
        "/api/me" -> me
        "/api/orgs/acme/teams/app/view" -> snapshot
        "/api/decisions?limit=20" -> decisions
        else -> error("Unexpected fixture path")
    })
}, release)
