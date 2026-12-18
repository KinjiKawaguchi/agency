package agency.android.app.held

import agency.android.client.held.HeldNames
import agency.android.client.inbox.RootChange
import agency.android.inbox.InboxWords
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import org.junit.Assert.*
import org.junit.Test

/** The gate of the button, as the held change's screen builds it: the kinds that put a key in the org are offered from the list's fields, and the confirmation is what refuses without the key. */
@OptIn(ExperimentalCoroutinesApi::class)
class HeldApprovalOfferTest {
    private val ja = InboxWords.forLanguage("ja").held
    /** A change as the node lists it, worded from what the list's own wire type reads of it: the fields are never put together by hand. */
    private fun listed(kind: String, what: String = "the node's words", member: String? = null, label: String? = null, unit: String? = null, changes: List<String>? = null) =
        RootChange("change-one", "acme", kind, what, "2026-12-10T00:00:00Z", member = member, label = label, unit = unit, changes = changes).fields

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
            val fields = listed(kind, member = "bob", label = "Phone")
            assertTrue("$kind: the button is drawn", screen.isOffered(fields))
            assertNull("$kind: the list has no key, so nothing is confirmed from it", screen.sentenceOf(fields))
        }
        val read = listed("addDevice", member = "bob", label = "Phone").copy(what = null, key = "KEY", keyCode = "7F3A-91C2-5E0D")
        assertEquals("bob のブラウザやアプリ「Phone」の追加\n照合コード: 7F3A-91C2-5E0D", screen.sentenceOf(read))
    }

    @Test fun aChangeTheAppCannotSayIsNotOffered() {
        val screen = ui()
        assertFalse(screen.isOffered(listed("unitChange", "words", member = "bob", unit = "web", changes = listOf("one"))))
        assertFalse(screen.isOffered(listed("addDevice", "words", member = "bob")))
    }
}
