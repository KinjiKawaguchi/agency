package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import org.junit.Assert.assertEquals
import org.junit.Test

/** What a member's page says they may do, and the units they are in. */
class MemberModelTest {
    @Test fun anAgentDecidesNothingSignsNothingAndReadsItsOwnTeamWhoeverIsLooking() {
        for (isViewer in listOf(true, false)) for (isRoot in listOf(true, false, null)) {
            assertEquals(listOf(Permission.DECIDES, Permission.SIGNS, Permission.READS), permissionsOf(ChartMemberKind.AGENT, isViewer, isRoot))
        }
    }

    @Test fun theOrgChangesOfTheRootKeyAreTheViewersOwnOnTheNodeThatHoldsIt() {
        assertEquals(listOf(Permission.DECIDES, Permission.ORG_CHANGES), permissionsOf(ChartMemberKind.PERSON, true, true))
        assertEquals(listOf(Permission.DECIDES), permissionsOf(ChartMemberKind.PERSON, true, false))
        assertEquals(listOf(Permission.DECIDES), permissionsOf(ChartMemberKind.PERSON, false, true))
        assertEquals(listOf(Permission.DECIDES), permissionsOf(ChartMemberKind.PERSON, false, false))
    }

    @Test fun aNodeThatDoesNotSayWhetherItHoldsTheRootKeyIsNotTakenToHoldIt() {
        assertEquals(listOf(Permission.DECIDES), permissionsOf(ChartMemberKind.PERSON, true, null))
    }

    @Test fun eachPermissionHasItsValue() {
        assertEquals("none", permissionValueKey(Permission.DECIDES, ChartMemberKind.AGENT))
        assertEquals("addressedToThem", permissionValueKey(Permission.DECIDES, ChartMemberKind.PERSON))
        assertEquals("holdsNoKey", permissionValueKey(Permission.SIGNS, ChartMemberKind.AGENT))
        assertEquals("ownTeam", permissionValueKey(Permission.READS, ChartMemberKind.AGENT))
        assertEquals("rootKeyHere", permissionValueKey(Permission.ORG_CHANGES, ChartMemberKind.PERSON))
    }

    @Test fun thePlacesAreTheOwnUnitAndTheUnitsTheyHeadInTheChartsOrder() {
        val chart = memberChart()
        val alice = chart.members.first { it.id == "alice" }
        assertEquals(listOf("Product" to false, "App" to true), placesOf(chart, alice).map { it.unit.id to it.isMain })
        assertEquals(listOf(true, false), placesOf(chart, alice).map { it.isHead })
        val builder = chart.members.first { it.id == "builder" }
        assertEquals(listOf("App"), placesOf(chart, builder).map { it.unit.id })
        assertEquals(listOf(false), placesOf(chart, builder).map { it.isHead })
    }

    @Test fun aMemberInNoUnitHasNoPlace() {
        val chart = memberChart()
        val nowhere = ChartMember("zed", "Zed", ChartMemberKind.PERSON, "member", null, null, emptyList(), null)
        assertEquals(emptyList<String>(), placesOf(chart, nowhere).map { it.unit.id })
    }
}
