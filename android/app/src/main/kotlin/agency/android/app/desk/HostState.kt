package agency.android.app.desk

import agency.android.app.admission.AdmissionUnavailable
import agency.android.app.enrollment.AccountChanged
import agency.android.app.enrollment.KeyUnavailable
import agency.android.app.signing.DecisionSigningUnavailable
import agency.android.app.decisions.HostDecisions
import agency.android.app.decisions.OutboxUnavailable
import agency.android.app.decisions.DecisionNotKept
import agency.android.client.inbox.RequestKey
import agency.android.client.node.*
import agency.android.client.reading.Reading
import agency.android.client.pairing.PairingStatus
import agency.android.inbox.*
import agency.android.inbox.item.ItemDraft

internal enum class HostProblem {
    ADDRESS, SIGN_IN, KEPT_SIGN_IN, CONNECTION, UPDATE_APP, UPDATE_NODE, HARDWARE, ENROLLMENT, ACCOUNT_CHANGED, LABEL, SAVED_DECISIONS, DECISION_NOT_KEPT, TALK_DISCARD,
}

internal fun hostProblem(error: Exception): HostProblem = when (error) {
    is agency.android.app.talk.storage.TalkRetirementIncomplete -> HostProblem.TALK_DISCARD
    is DecisionNotKept -> HostProblem.DECISION_NOT_KEPT
    is OutboxUnavailable -> HostProblem.SAVED_DECISIONS
    is AdmissionUnavailable -> HostProblem.SIGN_IN
    is agency.android.app.admission.credentials.CredentialUnavailable -> HostProblem.KEPT_SIGN_IN
    is DecisionSigningUnavailable -> HostProblem.HARDWARE
    is KeyUnavailable -> HostProblem.HARDWARE
    is AccountChanged -> HostProblem.ACCOUNT_CHANGED
    is NodeFailure -> when (error.reason) {
        Failure.INVALID_ADDRESS -> HostProblem.ADDRESS
        Failure.NOT_ADMITTED -> HostProblem.SIGN_IN
        Failure.UPDATE_APP -> HostProblem.UPDATE_APP
        Failure.UPDATE_NODE, Failure.CUSTODY_UNSUPPORTED -> HostProblem.UPDATE_NODE
        Failure.INVALID_DEVICE_LABEL -> HostProblem.LABEL
        Failure.PAIRING_MISMATCH -> HostProblem.ENROLLMENT
        else -> HostProblem.CONNECTION
    }
    else -> HostProblem.CONNECTION
}

internal sealed interface EnrollmentRead {
    data object Unavailable : EnrollmentRead
    data object Checking : EnrollmentRead
    data class Known(val status: PairingStatus) : EnrollmentRead
    data class Failed(val problem: HostProblem) : EnrollmentRead
}

internal data class HostState(
    val address: String? = null, val busy: Boolean = false, val problem: HostProblem? = null,
    val read: InboxReading = Reading.Loading, val org: String? = null,
    val enrollment: EnrollmentRead = EnrollmentRead.Unavailable,
    val list: InboxListState = InboxListState(), val selected: String? = null,
    val drafts: Map<RequestKey, ItemDraft> = emptyMap(),
    val decisions: HostDecisions? = null, val canTalk: Boolean = false,
    val messages: agency.android.app.talk.host.HostMessages? = null,
    val organizations: agency.android.app.admission.OrganizationHomeNode? = null,
    val recoveryAddress: String? = null, val disconnecting: Boolean = false,
)
