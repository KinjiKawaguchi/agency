package agency.android.client.organization.tasks

import agency.android.client.node.*
import agency.android.client.fixture
import agency.android.client.about
import agency.android.client.release
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class TasksLimitsTest {
    @Test fun epicTicketAndPullCountsIncludeTheirUpperBound() {
        fun item(ref: String) = Json.parseToJsonElement(ticket.replace("#1", ref)).jsonObject
        fun body(epics: List<JsonObject>, children: List<JsonObject> = emptyList()) = buildJsonObject {
            put("org", "acme"); put("generatedAt", "now")
            put("unavailable", JsonArray(emptyList()))
            put("teams", buildJsonArray { add(buildJsonObject {
                put("org", "acme"); put("team", "app"); put("generatedAt", "now")
                put("epics", JsonArray(epics)); put("withoutEpic", JsonArray(children))
            }) })
        }.toString()
        val f = TasksFixture()
        for (count in listOf(500, 501)) {
            f.body = body((1..count).map { JsonObject(item("p$it") + ("children" to JsonArray(emptyList()))) })
            assertEquals(count == 500, f.reader.read("acme") is TasksRead.Ready)
        }
        for (count in listOf(5000, 5001)) {
            f.body = body(emptyList(), (1..count).map { item("t$it") })
            assertEquals(count == 5000, f.reader.read("acme") is TasksRead.Ready)
        }
        for (count in listOf(50, 51)) {
            val pulls = buildJsonArray { (1..count).forEach { number -> add(buildJsonObject {
                put("repo", "acme/app"); put("number", number); put("title", "Change")
            }) } }
            f.body = body(emptyList(), listOf(JsonObject(item("one") + ("pullRequests" to pulls))))
            assertEquals(count == 50, f.reader.read("acme") is TasksRead.Ready)
        }
    }
    @Test fun nodeClientMakesTheTasksPortThroughTheSameHomeTransport() {
        val calls = mutableListOf<String>()
        val client = NodeClient(NodeTransport { path, _, posted ->
            calls.add(path); assertNull(posted)
            NodeResponse(200, when (path) {
                "/api/about" -> about.replace("deviceCustody", "tickets")
                "/api/me" -> fixture("me")
                "/api/orgs/acme/tickets" -> tasksBody()
                else -> error("Unexpected route")
            })
        }, release)
        assertTrue(client.organizations().unitPage.tasks!!.read("acme") is TasksRead.Ready)
        assertEquals(listOf("/api/about", "/api/me", "/api/orgs/acme/tickets"), calls)
    }
    @Test fun textLimitsCountUnicodeScalarsAndDoNotCountUtf16Units() {
        val f = TasksFixture()
        f.body = tasksBody().replace("A\\nB", "😀".repeat(200))
        assertTrue(f.reader.read("acme") is TasksRead.Ready)
        f.body = tasksBody().replace("A\\nB", "😀".repeat(201))
        assertEquals(TasksRead.Failed(Failure.INVALID_RESPONSE), f.reader.read("acme"))
    }
}
