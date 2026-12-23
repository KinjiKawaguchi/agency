package agency.android.client.notices

import agency.android.client.fixture
import agency.android.client.fixtureClient
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The nodes of the owner's teams that were silent, as `/api/me` gives them: read whole or not at all, and never for a guest. */
class TeamNodeNoticesTest {
    private val older = fixture("me-root-changes")
    private val entry = mapOf(
        "org" to "\"acme\"", "node" to "\"0123456789abcdef\"", "since" to "\"2026-12-20T00:00:00Z\"", "state" to "\"gone\"",
        "team" to "\"app\"", "label" to "\"App\"", "teams" to "2",
    )

    private fun json(fields: Map<String, String?>) =
        fields.filterValues { it != null }.entries.joinToString(",", "{", "}") { (name, value) -> "\"$name\":$value" }
    private fun me(extra: String) = fixtureClient(me = older.replaceFirst("{", "{$extra,")).inbox().me
    private fun read(list: String) = me("\"teamNodeNotices\":$list").teamNodes

    @Test fun aNodeInEachStateIsRead() {
        val silent = TeamNodeNotice("acme", "0123456789abcdef", "2026-12-20T00:00:00Z", false, "app", "App", 2)
        assertEquals(listOf(silent), read("[${json(entry)}]"))
        assertEquals(listOf(silent.copy(isBack = true)), read("[${json(entry + ("state" to "\"back\""))}]"))
    }

    @Test fun aNodeOfThisReleaseSaysThemAndAnOlderOneDoesNot() {
        assertEquals(emptyList<TeamNodeNotice>(), fixtureClient(me = fixture("me")).inbox().me.teamNodes)
        assertNull(fixtureClient(me = older).inbox().me.teamNodes)
    }

    @Test fun aLabelIsMadePrintable() {
        assertEquals("App?x", read("[${json(entry + ("label" to "\"App\\u202ex\""))}]")?.single()?.label)
    }

    @Test fun anEntryThatCannotBeReadLeavesTheListUnsaidAndTheInboxReadable() {
        val wrong = listOf(
            "org" to "\"../x\"", "node" to "\"http://node.example\"", "since" to "\"yesterday\"", "state" to "\"slow\"",
            "team" to "7", "label" to "\"\"", "teams" to "0", "teams" to "\"2\"",
        ) + entry.keys.map { it to null }
        for (field in wrong) assertNull("$field", read("[${json(entry)},${json(entry + field)}]"))
        for (list in listOf("null", "{}", "\"none\"", "[1]", many(501))) assertNull(list.take(20), read(list))
        assertEquals(500, read(many(500))?.size)
    }

    private fun many(count: Int) = List(count) { json(entry) }.joinToString(",", "[", "]")

    @Test fun aGuestIsToldNothingWhateverTheNodeSends() {
        for (guest in listOf("null", "{\"member\":\"carol\",\"org\":\"acme\"}"))
            assertNull(guest, me("\"guest\":$guest,\"teamNodeNotices\":[${json(entry)}]").teamNodes)
    }
}
