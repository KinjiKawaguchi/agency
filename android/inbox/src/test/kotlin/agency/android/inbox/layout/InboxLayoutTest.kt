package agency.android.inbox.layout

import org.junit.Assert.*
import org.junit.Test

class InboxLayoutTest {
    @Test fun panesChangeAtTheApprovedWidths() {
        assertEquals(InboxLayout.PHONE, InboxLayout.forWidth(390f))
        assertEquals(InboxLayout.PHONE, InboxLayout.forWidth(719.9f))
        assertEquals(InboxLayout.WIDE, InboxLayout.forWidth(720f))
        assertEquals(InboxLayout.WIDE, InboxLayout.forWidth(1399.9f))
        assertEquals(InboxLayout.THREE_COLUMNS, InboxLayout.forWidth(1400f))
        assertEquals(InboxLayout.THREE_COLUMNS, InboxLayout.forWidth(1760f))
    }
}
