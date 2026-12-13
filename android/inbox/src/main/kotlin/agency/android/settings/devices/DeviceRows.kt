package agency.android.settings.devices

import agency.android.client.pairing.DeviceList

/** One browser or app of the account: a key is one device, whatever the number of orgs that list it. */
data class DeviceRow(val publicKey: String, val id: String, val name: String, val addedAt: String?, val isThisDevice: Boolean)

/**
 * The account's devices as the list draws them: one row for each key, this app's own first (the owner's picture puts 「この端末」 at the top), the others in the order the node lists them.
 * `ownPublicKey` is this app's key; none when it has none, and then no row is this device.
 */
fun deviceRows(list: DeviceList, ownPublicKey: String?): List<DeviceRow> =
    list.orgs.flatMap { it.devices }.distinctBy { it.publicKey }
        .map { DeviceRow(it.publicKey, it.id, shownName(it.label), it.addedAt, ownPublicKey != null && it.publicKey == ownPublicKey) }
        .sortedByDescending { it.isThisDevice }
