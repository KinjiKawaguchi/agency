package agency.android.client.organization.budget

import agency.android.client.node.Failure
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #2285: isolate numeric limits from the separate exceeded relation. */
class BudgetCountTest {
    @Test fun wholeDollarCountsMustBeExactAndSafeIndependentlyOfAllocation() {
        val f = BudgetFixture()
        for (cap in listOf("-1", "1.5", "9007199254740992", "\"20\"", "null")) {
            f.body = unitsBody("""{"unit":"root","spentUsd":0,"capUsd":$cap,"state":"ok"}""")
            assertEquals(cap, BudgetRead.Failed(Failure.INVALID_RESPONSE), f.reader.units("acme"))
        }
        for (cap in listOf(0L, 1L, 1_000_000L, 9_007_199_254_740_991L)) {
            f.body = unitsBody("""{"unit":"root","spentUsd":0,"capUsd":$cap,"state":"ok"}""")
            assertEquals(cap, (f.reader.units("acme") as BudgetRead.Ready).value.units.single().amount.cap)
        }
    }
}
