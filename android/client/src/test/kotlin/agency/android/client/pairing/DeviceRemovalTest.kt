package agency.android.client.pairing

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import org.junit.Assert.*
import org.junit.Test

/** What removing a device means org by org: demo keys and ids only, and nothing here sends anything. */
class DeviceRemovalTest {
    private fun devices(org: String, vararg listed: Pair<String, String>) = OrgDevices(org, listed.map { (id, key) -> Device(id, key, "Label $id") })
    private fun list(vararg orgs: OrgDevices) = DeviceList(orgs.toList(), emptyList())
    private val phone = "d-phone" to "key-phone"
    private val laptop = "d-laptop" to "key-laptop"
    private val tablet = "d-tablet" to "key-tablet"

    @Test fun oneOrgThatListsBothIsRemovedFromUnderThisAppsOwnIdThere() {
        val plan = removalPlanOf(list(devices("acme", phone, laptop)), devicePublicKey = "key-laptop", ownPublicKey = "key-phone")
        assertEquals(listOf(OrgRemoval("acme", "d-laptop", "d-phone", isLast = false)), plan.orgs)
        assertEquals(plan.orgs, plan.signedIn)
        assertTrue(plan.lastIn.isEmpty() && plan.unsignedIn.isEmpty())
        assertFalse(plan.isThisDevice)
        assertTrue(plan.isRemovable)
    }

    @Test fun theDeviceHasItsOwnIdInEachOrgAndOnlyTheOrgsThatListItArePlanned() {
        val plan = removalPlanOf(
            list(devices("acme", phone, "d-l1" to "key-laptop"), devices("other", phone, "d-l2" to "key-laptop"), devices("third", phone, tablet)),
            "key-laptop", "key-phone",
        )
        assertEquals(listOf("acme" to "d-l1", "other" to "d-l2"), plan.orgs.map { it.org to it.deviceId })
        assertEquals(listOf("d-phone", "d-phone"), plan.orgs.map { it.signerId })
    }

    @Test fun anOrgWhereThisAppIsNotAddedIsKeptListingTheDeviceAndIsNotSignedIn() {
        val plan = removalPlanOf(list(devices("acme", phone, laptop), devices("other", tablet, laptop)), "key-laptop", "key-phone")
        assertEquals(listOf("other"), plan.unsignedIn)
        assertEquals(listOf("acme"), plan.signedIn.map { it.org })
        assertTrue("it is removable where this app signs", plan.isRemovable)
        assertNull(plan.orgs.single { it.org == "other" }.signerId)
    }

    @Test fun aDeviceListedOnlyWhereThisAppCannotSignIsNotRemovable() {
        val plan = removalPlanOf(list(devices("acme", tablet, laptop)), "key-laptop", "key-phone")
        assertFalse(plan.isRemovable)
        assertEquals(listOf("acme"), plan.unsignedIn)
    }

    @Test fun theLastDeviceOfAnOrgIsRefusedForTheWholePlan() {
        val plan = removalPlanOf(list(devices("acme", phone, laptop), devices("solo", laptop)), "key-laptop", "key-phone")
        assertEquals(listOf("solo"), plan.lastIn)
        assertEquals(listOf(false, true), plan.orgs.map { it.isLast })
        assertFalse(plan.isRemovable)
    }

    @Test fun aDeviceNoOrgListsIsNotRemovableAndHasNoOrgs() {
        val plan = removalPlanOf(list(devices("acme", phone, laptop)), "key-gone", "key-phone")
        assertTrue(plan.orgs.isEmpty())
        assertFalse(plan.isRemovable)
    }

    @Test fun removingThisAppsOwnDeviceIsSaidSoAndItSignsForItself() {
        val plan = removalPlanOf(list(devices("acme", phone, laptop)), "key-phone", "key-phone")
        assertTrue(plan.isThisDevice)
        assertEquals("d-phone", plan.orgs.single().signerId)
        assertEquals("d-phone", plan.orgs.single().deviceId)
    }

    @Test fun anIdThatIsNoIdRefusesTheAnswerAndNoPlanIsMade() {
        for (bad in listOf("", "D-phone", "d/phone", "d phone", "-d", "d-" + "x".repeat(40), "..")) {
            val inDevice = list(devices("acme", phone, bad to "key-laptop"))
            val inSigner = list(devices("acme", bad to "key-phone", laptop))
            val inOrg = list(devices(bad, phone, laptop))
            for (answer in listOf(inDevice, inSigner, inOrg))
                assertEquals(bad, Failure.INVALID_RESPONSE, assertThrows(NodeFailure::class.java) { removalPlanOf(answer, "key-laptop", "key-phone") }.reason)
        }
        assertEquals("an id of the most characters is taken", "a" + "b".repeat(39), removalPlanOf(list(devices("acme", phone, ("a" + "b".repeat(39)) to "key-laptop")), "key-laptop", "key-phone").orgs.single().deviceId)
    }
}
