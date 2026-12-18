package agency.android.app.held

import agency.android.client.held.HeldFields
import agency.android.client.held.HeldNames
import agency.android.inbox.InboxWords
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.*
import org.junit.Test

/** The gate of the button, as the held change's screen builds it: the kinds that put a key in the org are offered from the list's fields, and the confirmation is what refuses without the key. */
@OptIn(ExperimentalCoroutinesApi::class)
class HeldApprovalOfferTest {
    private val ja = InboxWords.forLanguage("ja").held
    private fun ui() = heldApprovalUi(
        HeldApprovalController(
            jobs = TestScope(), io = kotlinx.coroutines.Dispatchers.Unconfined, terms = { error("not read") }, send = { _, _ -> error("not sent") },
            nodeTime = { java.time.Instant.EPOCH }, sign = { error("not signed") }, contextOf = { null }, isCurrent = { true },
        ),
        HeldNames.NONE, ja, { it }, {},
    )

    @Test fun aChangeThatPutsAKeyInTheOrgIsOfferedFromTheListsFieldsAndConfirmedOnlyWithTheKey() {
        val screen = ui()
        for (kind in listOf("addMember", "addDevice", "claimSeat")) {
            val listed = HeldFields(kind, "acme", "the node's words", member = "bob", label = "Phone")
            assertTrue("$kind: the button is drawn", screen.isOffered(listed))
            assertNull("$kind: the list has no key, so nothing is confirmed from it", screen.sentenceOf(listed))
        }
        val read = HeldFields("addDevice", "acme", null, member = "bob", label = "Phone", key = "KEY", keyCode = "7F3A-91C2-5E0D")
        assertEquals("bob のブラウザやアプリ「Phone」の追加\n照合コード: 7F3A-91C2-5E0D", screen.sentenceOf(read))
    }

    @Test fun aChangeTheAppCannotSayIsNotOffered() {
        val screen = ui()
        assertFalse(screen.isOffered(HeldFields("unitChange", "acme", "words", member = "bob", unit = "web", changes = listOf("one"))))
        assertFalse(screen.isOffered(HeldFields("addDevice", "acme", "words", member = "bob")))
    }
}
