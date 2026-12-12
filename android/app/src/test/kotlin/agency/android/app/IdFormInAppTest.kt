package agency.android.app

import agency.android.app.admission.credentials.KeptCredential
import agency.android.app.enrollment.KeyScope
import agency.android.app.talk.drafts.DraftScope
import agency.android.client.node.ID_FORM
import agency.android.client.node.NodeAddress
import agency.android.client.talk.ConversationKey
import org.junit.Assert.*
import org.junit.Test

/** The app's stores take and refuse the ids the client does: the account of a kept sign-in and of a device key, the org and the team of a draft. */
class IdFormInAppTest {
    private val address = NodeAddress.parse("https://example.test")
    private val taken = listOf("a", "0", "a-b", "a-", "1-2", "x".repeat(40), "a" + "-".repeat(39))
    private val refused = listOf(
        "", "x".repeat(41), "A", "aB", "-a", "-", "a/b", "/a", "a\\b", "a.b", "..", "../a", "a b", " a", "a\n", "a\u0000", "a%2f", "a_b", "é", "ａ", "a​",
    )

    private fun refuses(block: () -> Any?): Boolean = try { block(); false } catch (_: IllegalArgumentException) { true }

    @Test fun theFormTheAppChecksAgainstIsTheClientsAtItsBounds() {
        for (id in taken) assertTrue(id, id.matches(ID_FORM))
        for (id in refused) assertFalse(id, id.matches(ID_FORM))
        assertEquals(40, "x".repeat(40).length)
    }

    @Test fun aKeptSignInTakesAnAccountTheClientTakesAndRefusesTheOthers() {
        for (id in taken) assertEquals(id, KeptCredential(address, id, "fixture.token").account)
        for (id in refused) assertTrue(id, refuses { KeptCredential(address, id, "fixture.token") })
    }

    @Test fun aDeviceKeyScopeTakesAnAccountTheClientTakesAndRefusesTheOthers() {
        for (id in taken) assertEquals(id, KeyScope(address.origin, id).account)
        for (id in refused) assertTrue(id, refuses { KeyScope(address.origin, id) })
    }

    @Test fun aDraftScopeTakesAnOrgAndATeamTheClientTakesAndRefusesTheOthers() {
        val owner = KeyScope(address.origin, "alice")
        for (id in taken) {
            assertEquals(id, DraftScope(owner, ConversationKey(id, "app", "builder")).conversation.org)
            assertEquals(id, DraftScope(owner, ConversationKey("acme", id, "builder")).conversation.team)
        }
        for (id in refused) {
            assertTrue("org $id", refuses { DraftScope(owner, ConversationKey(id, "app", "builder")) })
            assertTrue("team $id", refuses { DraftScope(owner, ConversationKey("acme", id, "builder")) })
        }
    }
}
