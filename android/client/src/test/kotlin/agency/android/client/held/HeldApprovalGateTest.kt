package agency.android.client.held

import agency.android.client.*
import org.junit.Assert.*
import org.junit.Test

/** The owner's app offers an approval only toward a node that gives `rootApprovals` in `/api/me`, to the owner, as a list. */
class HeldApprovalGateTest {
    private val original = fixture("me-root-changes")

    private fun withField(field: String) = original.replaceFirst("{", "{$field,")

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
