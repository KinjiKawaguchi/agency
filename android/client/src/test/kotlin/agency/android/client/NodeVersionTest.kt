package agency.android.client

import agency.android.client.node.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NodeVersionTest {
    private val release = AppRelease("1.0.0", "1")
    private fun about(node: String?) = """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":[]${
        if (node == null) "" else ""","node":${kotlinx.serialization.json.JsonPrimitive(node)}"""}}"""

    private fun client(answer: String, status: Int = 200, asked: MutableList<String> = mutableListOf()) = NodeClient(NodeTransport { path, _, _ ->
        asked += path
        NodeResponse(status, answer)
    }, release)

    private fun refused(answer: String): Failure =
        try { client(answer).nodeVersion(); throw AssertionError("accepted") } catch (failure: NodeFailure) { failure.reason }

    @Test fun theVersionIsTheTextTheNodeGaveOfItself() {
        val asked = mutableListOf<String>()
        assertEquals("0.8.0", client(about("0.8.0"), asked = asked).nodeVersion())
        assertEquals(listOf("/api/about"), asked)
        assertEquals("1.2.3-rc.1+build.5", client(about("1.2.3-rc.1+build.5")).nodeVersion())
        assertEquals("v".repeat(64), client(about("v".repeat(64))).nodeVersion())
    }

    @Test fun aNodeThatListsMoreThanSixtyFourCapabilitiesIsRead() {
        listOf(65, 512, 513).forEach { count ->
            val names = (0 until count - 1).map { "c$it" } + "pushDevice"
            val answer = """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":[${names.joinToString(",") { "\"$it\"" }}],"node":"0.8.0"}"""
            val capabilities = client(answer).about().capabilities
            assertEquals("$count names", count, capabilities.size)
            assertTrue("$count names", "pushDevice" in capabilities && "c0" in capabilities)
        }
    }

    @Test fun anAnswerWithNoVersionOrOneThatIsNotTextIsNotAVersion() {
        assertEquals(Failure.INVALID_RESPONSE, refused(about(null)))
        assertEquals(Failure.INVALID_RESPONSE, refused(about("")))
        assertEquals(Failure.INVALID_RESPONSE, refused(about("v".repeat(65))))
        assertEquals(Failure.INVALID_RESPONSE, refused(about(" 0.8.0")))
        assertEquals(Failure.INVALID_RESPONSE, refused(about("0.8.0 ")))
        assertEquals(Failure.INVALID_RESPONSE, refused(about("0.8‮.0")))
        assertEquals(Failure.INVALID_RESPONSE, refused(about("0.8\u0000.0")))
        assertEquals(Failure.INVALID_RESPONSE, refused(
            """{"contracts":{"clientApi":{"current":1,"oldest":1}},"capabilities":[],"node":8}"""))
    }

    @Test fun aNodeTheAppCannotTalkToIsNotAskedForItsVersion() {
        val old = """{"contracts":{"clientApi":{"current":2,"oldest":2}},"capabilities":[],"node":"0.8.0"}"""
        assertEquals(Failure.UPDATE_APP, refused(old))
        val tooOld = """{"contracts":{"clientApi":{"current":0,"oldest":0}},"capabilities":[],"node":"0.8.0"}"""
        assertEquals(Failure.UPDATE_NODE, refused(tooOld))
    }

    @Test fun aRedirectOrASignInPageIsNotAnAnswer() {
        listOf(301, 302, 307, 401).forEach { status ->
            val failure = try { client(about("0.8.0"), status).nodeVersion(); null } catch (failure: NodeFailure) { failure.reason }
            assertTrue("$status is not accepted", failure != null)
        }
    }
}
