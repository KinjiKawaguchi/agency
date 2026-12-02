package agency.android.app.admission

import agency.android.client.inbox.InboxSnapshot
import agency.android.client.node.*
import agency.android.client.pairing.*

/** Admission supplies a node session; enrollment never obtains admission credentials. */
internal fun interface Admission {
    fun open(address: NodeAddress): HomeNode
}

internal interface HomeNode {
    fun inbox(): InboxSnapshot
    fun decisionTime(): java.time.Instant
    fun sendDecision(submission: SignedDecisionSubmission): DecisionReply
    fun devices(): DeviceList
    fun requestDevice(label: String, identity: PairingIdentity): DeviceRequest
}

internal class AdmissionUnavailable : Exception("Android sign-in is not available for this node.")
