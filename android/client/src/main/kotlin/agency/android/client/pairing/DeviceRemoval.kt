package agency.android.client.pairing

import agency.android.client.node.nodeId

/** One org that lists the device being removed, and what this app can do there. */
data class OrgRemoval(
    val org: String,
    /** The id the device has in this org. */
    val deviceId: String,
    /** The id this app's own device has in this org, which signs the removal; none when this app is not added there. */
    val signerId: String?,
    /** The account has no other device in this org, so nothing there could sign after this one is gone. */
    val isLast: Boolean,
)

/**
 * What removing one device means, org by org: a device is listed in each org of its person separately, and one signed change removes it from one org. [isThisDevice] says the device being
 * removed is the one signing.
 */
data class RemovalPlan(val orgs: List<OrgRemoval>, val isThisDevice: Boolean) {
    /** The orgs in which it is the only device: the removal is refused as a whole while there is one. */
    val lastIn: List<String> = orgs.filter { it.isLast }.map { it.org }

    /** The orgs this app cannot sign in, which keep listing the device. */
    val unsignedIn: List<String> = orgs.filter { it.signerId == null }.map { it.org }

    /** The orgs the removal is sent to, in the order the node lists them. */
    val signedIn: List<OrgRemoval> = orgs.filter { it.signerId != null }

    /** Whether the device may be removed from here: it is listed somewhere, is the last one nowhere, and this app can sign in at least one org that lists it. */
    val isRemovable: Boolean = orgs.isNotEmpty() && lastIn.isEmpty() && signedIn.isNotEmpty()
}

/**
 * The plan for the device whose key is [devicePublicKey], from the node's list of the account's devices and this app's own key. Every id of the answer that the plan carries is checked as
 * an id: a list with another form refuses the answer (`INVALID_RESPONSE`), so no change is built for it.
 */
fun removalPlanOf(list: DeviceList, devicePublicKey: String, ownPublicKey: String): RemovalPlan {
    val orgs = list.orgs.mapNotNull { listed ->
        val device = listed.devices.firstOrNull { it.publicKey == devicePublicKey } ?: return@mapNotNull null
        OrgRemoval(
            org = nodeId(listed.org), deviceId = nodeId(device.id),
            signerId = listed.devices.firstOrNull { it.publicKey == ownPublicKey }?.let { nodeId(it.id) },
            isLast = listed.devices.size == 1,
        )
    }
    return RemovalPlan(orgs, isThisDevice = devicePublicKey == ownPublicKey)
}
