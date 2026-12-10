package agency.android.client.node

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** The one id form every reader and every path of the client shares: what is taken as an id, whether it is built into a path or read from an answer. */
class IdFormTest {
    private val taken = listOf("a", "0", "a-b", "a-", "1-2", "a--b", "x".repeat(40), "a" + "-".repeat(39), "0".repeat(40))
    private val refused = listOf(
        "", "x".repeat(41), "a" + "-".repeat(40), "A", "aB", "Zeta", "-a", "-", "--a",
        "a/b", "/a", "a/", "a\\b", "a.b", ".a", "..", "../a", "a b", " a", "a ", "a\n", "a\u0000", "a%2f", "a_b", "a+b", "é", "ａ", "a​",
    )

    private fun failure(block: () -> Any?): Failure? = try { block(); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun anIdOfFortyCharactersIsTakenAndOneOfFortyOneIsNot() {
        assertEquals(40, "x".repeat(40).length)
        assertEquals("x".repeat(40), pathId("x".repeat(40)))
        assertEquals(Failure.INVALID_INPUT, failure { pathId("x".repeat(41)) })
        assertEquals("x".repeat(40), nodeId("x".repeat(40)))
        assertEquals(Failure.INVALID_RESPONSE, failure { nodeId("x".repeat(41)) })
    }

    @Test fun theFormTakesLowercaseLettersDigitsAndHyphensWithoutALeadingHyphen() {
        for (id in taken) {
            assertTrue(id, ID_FORM.matches(id))
            assertEquals(id, pathId(id))
            assertEquals(id, nodeId(id))
        }
    }

    @Test fun anInputIsRefusedAsInputAndAnAnswerAsAnAnswer() {
        for (id in refused) {
            assertFalse(id, ID_FORM.matches(id))
            assertEquals(id, Failure.INVALID_INPUT, failure { pathId(id) })
            assertEquals(id, Failure.INVALID_RESPONSE, failure { nodeId(id) })
        }
    }

    @Test fun aMemberThatIsAnIdIsTakenByTheSameForm() {
        for (id in taken) assertEquals(id, buildJsonObject { put("id", id) }.id("id"))
        for (id in refused.filter { it.isNotEmpty() }) {
            assertEquals(id, Failure.INVALID_RESPONSE, failure { buildJsonObject { put("id", id) }.id("id") })
        }
        for (bad in listOf("""{"id":5}""", """{"id":null}""", """{"id":""}""", """{}""")) {
            assertEquals(bad, Failure.INVALID_RESPONSE, failure { Json.parseToJsonElement(bad).jsonObject.id("id") })
        }
    }

    @Test fun theWritePathsAreBuiltFromTheSameForm() {
        for (id in taken) {
            assertTrue(id, isPluginSwitchPath("/api/plugins/$id/on"))
            assertTrue(id, isPluginWritePath("/api/orgs/$id/units/$id/plugins/$id"))
        }
        for (id in refused.filter { it.isNotEmpty() && '/' !in it }) {
            assertFalse(id, isPluginSwitchPath("/api/plugins/$id/off"))
            assertFalse(id, isPluginWritePath("/api/orgs/$id/units/u/plugins/p"))
            assertFalse(id, isPluginWritePath("/api/orgs/o/units/$id/plugins/p"))
            assertFalse(id, isPluginWritePath("/api/orgs/o/units/u/plugins/$id"))
        }
        assertFalse(isPluginSwitchPath("/api/plugins/${"x".repeat(41)}/on"))
        assertFalse(isPluginWritePath("/api/orgs/o/units/u/plugins/${"x".repeat(41)}"))
    }
}
