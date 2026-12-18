package agency.android.client.node

import org.junit.Assert.*
import org.junit.Test

/** The two paths a unit's target is set and taken out on, the only paths a POST of a target goes to. */
class TargetWritePathTest {
    @Test fun thePathsAreBuiltFromTwoIdsThatAreCheckedAsPathParts() {
        assertEquals("/api/orgs/acme/units/app/targets", targetWritePath("acme", "app", isClear = false))
        assertEquals("/api/orgs/acme/units/app/targets/clear", targetWritePath("acme", "app", isClear = true))
        for ((org, unit) in listOf(".." to "app", "acme" to "../app", "acme" to "app%2Fx", "Acme" to "app", "acme" to "", "a/b" to "app", "acme" to "app?x=1")) {
            assertEquals("$org $unit", Failure.INVALID_INPUT, assertThrows(NodeFailure::class.java) { targetWritePath(org, unit, isClear = false) }.reason)
        }
    }

    @Test fun onlyThoseFormsMatchExactly() {
        assertTrue(isTargetSetPath("/api/orgs/acme/units/app/targets"))
        assertFalse(isTargetSetPath("/api/orgs/acme/units/app/targets/clear"))
        assertTrue(isTargetClearPath("/api/orgs/acme/units/app/targets/clear"))
        assertFalse(isTargetClearPath("/api/orgs/acme/units/app/targets"))
        val others = listOf("/api/orgs/acme/units/app/target", "/api/orgs/acme/units/app/targets/", "/api/orgs/acme/units/app/targets/clear/", "/api/orgs/acme/units/app/targets/remove",
            "/api/orgs/acme/units/app/targets?x=1", "/api/orgs/acme/units/app/targets/clear?x=1", "/api/orgs/acme/units/../targets", "/api/orgs/acme/units/app%2Fx/targets",
            "//evil.example/api/orgs/acme/units/app/targets", "/api/orgs/Acme/units/app/targets", "/api/orgs/acme/teams/app/targets", "/x/api/orgs/acme/units/app/targets",
            "/api/orgs/acme/units/app/targets\n", " /api/orgs/acme/units/app/targets", "/api/orgs/acme/units/app/targetsclear")
        for (path in others) assertFalse(path, isTargetSetPath(path) || isTargetClearPath(path))
    }
}
