package agency.android.client.organization.state

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import org.junit.Assert.*
import org.junit.Test

class ActivityFieldsTest {
    @Test fun knownWorkEventsKeepTheirKindsAndOnlyShownFields() {
        for (kind in listOf("itemAdded", "statusChanged", "prOpened", "prMerged")) {
            val event = read(kind, """, "assignee":"writer", "from":"inProgress", "to":"release"""")
            assertEquals(UnitEvent.Item("event-1", at, kind, "app#12", "A task", "writer",
                if (kind == "statusChanged") "inProgress" else null,
                if (kind == "statusChanged") "release" else null), event)
        }
        assertNull((read("itemAdded") as UnitEvent.Item).assignee)
    }
    @Test fun aPullRequestKeepsWhoOpenedOrMergedItAndNoOtherKindDoes() {
        for (kind in listOf("prOpened", "prMerged")) {
            assertEquals("builder-1", (read(kind, """, "by":"builder-1"""") as UnitEvent.Item).by)
            assertNull((read(kind) as UnitEvent.Item).by)
        }
        for (kind in listOf("itemAdded", "statusChanged")) {
            assertNull((read(kind, """, "by":"builder-1", "from":"next", "to":"done"""") as UnitEvent.Item).by)
        }
    }
    @Test fun aMalformedKnownEventIsUnreadableRatherThanAnInventedEvent() {
        for (extra in listOf(""", "from":"future", "to":"release"""",
            """, "from":"inProgress", "to":true""")) {
            try { read("statusChanged", extra); fail("Malformed state was accepted") }
            catch (e: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, e.reason) }
        }
        try { read("itemAdded", title = "x".repeat(201)); fail("Overlong title was accepted") }
        catch (e: NodeFailure) { assertEquals(Failure.INVALID_RESPONSE, e.reason) }
    }
    private fun read(kind: String, extra: String = "", title: String = "A task"): UnitEvent = readActivity(
        """{"org":"acme","team":"app","generatedAt":"$at","events":[{"id":"event-1","at":"$at","kind":"$kind","ref":"app#12","title":"$title"$extra}],"truncated":false}""",
        "acme", "app", "2026-12-04T10:00:00Z").events.single()
    companion object { const val at = "2026-12-04T10:01:00Z" }
}
