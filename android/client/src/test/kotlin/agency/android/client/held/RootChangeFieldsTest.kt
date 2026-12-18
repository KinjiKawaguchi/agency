package agency.android.client.held

import agency.android.client.inbox.RootChange
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Test

/** The fields a held change is worded from are read leniently: one in a form this client does not read is left out and takes neither the change nor the others away. */
class RootChangeFieldsTest {
    private val json = Json { ignoreUnknownKeys = true }
    private fun read(extra: String): RootChange =
        json.decodeFromString("""{"id":"c","org":"acme","kind":"setAim","what":"w","receivedAt":"2026-12-10T00:00:00Z"$extra}""")

    @Test fun theFieldsAreRead() {
        val change = read(""","team":"app","epic":"P-12","kpi":"k","replaces":"j","unit":"web","value":"500","by":"2026-12-31","weeklyBudgetUsd":7,"custody":["hardware","browser"],"changes":["a","b"]""")
        assertEquals(HeldFields("setAim", "acme", "w", null, null, null, "app", "P-12", "k", "j", "web", "500", "2026-12-31", 7L, listOf("hardware", "browser"), listOf("a", "b")), change.fields)
    }

    @Test fun aFieldInAFormThatIsNotReadIsLeftOutAndTheOthersStay() {
        val change = read(""","team":7,"epic":"","by":null,"value":"5","weeklyBudgetUsd":"7","custody":"hardware","changes":[1,"a"]""")
        assertEquals("5", change.value)
        assertNull(change.team); assertNull(change.epic); assertNull(change.by); assertNull(change.weeklyBudgetUsd); assertNull(change.custody); assertNull(change.changes)
        assertNull(read(""","weeklyBudgetUsd":-1""").weeklyBudgetUsd)
        assertNull(read(""","weeklyBudgetUsd":1.5""").weeklyBudgetUsd)
        assertNull(read(""","custody":[]""").custody)
        assertEquals(0L, read(""","weeklyBudgetUsd":0""").weeklyBudgetUsd)
    }

    @Test fun aChangeWithNoOtherFieldIsAsItWas() {
        val change = read("")
        assertNull(change.team); assertNull(change.custody); assertEquals("setAim", change.kind)
    }
}
