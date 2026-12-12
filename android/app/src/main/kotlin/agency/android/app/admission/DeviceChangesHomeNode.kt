package agency.android.app.admission

import agency.android.client.pairing.DeviceChangeResult

/** Optional sender of the account's signed changes of the account's devices, supplied by an admitted node adapter. */
internal interface DeviceChangesHomeNode {
    /** Sends the signed document as it is: what the send came to, never an exception for a send that may have gone out. */
    fun sendDeviceChange(signedChange: String): DeviceChangeResult
}
