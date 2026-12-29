package agency.android.client.held

import agency.android.client.*
import org.junit.Assert.*
import org.junit.Test

/** The owner's app offers an approval only toward a node that lists `heldApprovals`, or gives `rootApprovals` in `/api/me` as a list, and only to the owner. */
class HeldApprovalGateTest {
    private val original = fixture("me-root-changes")
    private val named = about.replace("\"deviceCustody\"", "\"deviceCustody\",\"heldApprovals\"")

    private fun withField(field: String) = original.replaceFirst("{", "{$field,")

    @Test fun aNodeThatListsTheNameTakesThemWithoutTheList() {
        assertNotNull(fixtureClient(me = original, described = named).heldApprovals())
        assertTrue(fixtureClient(me = original, described = named).inbox().me.takesHeldApprovals)
    }

    @Test fun aGuestIsOfferedNoneByTheNameEither() {
        for (value in listOf("null", "false", "{}", "\"future\"")) for (field in listOf("\"guest\":$value", "\"guest\":$value,\"rootApprovals\":[]")) {
            assertNull(field, fixtureClient(me = withField(field), described = named).heldApprovals())
        }
        assertFalse(fixtureClient(me = withField("\"guest\":null"), described = named).inbox().me.takesHeldApprovals)
    }

    @Test fun theNodesNamesAreReadOnlyWhenMeDoesNotSayIt() {
        val asked = mutableListOf<String>()
        fixtureClient(me = withField("\"rootApprovals\":[]"), asked = { asked += it }).heldApprovals()
        assertEquals(listOf("/api/me"), asked)
        asked.clear()
        fixtureClient(me = withField("\"guest\":null"), asked = { asked += it }, described = named).heldApprovals()
        assertEquals("a guest is offered none, so the node's names are not read", listOf("/api/me"), asked)
    }

    @Test fun aNodeThatGivesTheListIsOneThatTakesApprovals() {
        for (list in listOf("[]", """[{"org":"acme","id":"x","device":"d-demo","version":3,"kind":"setAim","what":"w"}]"""))
            assertNotNull(list, fixtureClient(me = withField("\"rootApprovals\":$list")).heldApprovals())
    }

    @Test fun aNodeThatLeavesItOutOrGivesAnotherShapeTakesNone() {
        assertNull(fixtureClient(me = original).heldApprovals())
        for (value in listOf("null", "false", "{}", "\"future\"", "0"))
            assertNull(value, fixtureClient(me = withField("\"rootApprovals\":$value")).heldApprovals())
    }

    @Test fun aGuestNeverHasThemWhatEverTheGuestFieldIs() {
        for (value in listOf("null", "false", "{}", "\"future\""))
            assertNull(value, fixtureClient(me = withField("\"guest\":$value,\"rootApprovals\":[]")).heldApprovals())
    }

    @Test fun theOwnersReadOfMeCarriesTheSameSign() {
        assertTrue(fixtureClient(me = withField("\"rootApprovals\":[]")).inbox().me.takesHeldApprovals)
        assertFalse(fixtureClient(me = original).inbox().me.takesHeldApprovals)
        assertFalse(fixtureClient(me = withField("\"guest\":null,\"rootApprovals\":[]")).inbox().me.takesHeldApprovals)
    }
}
