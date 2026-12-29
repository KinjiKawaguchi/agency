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
import agency.android.client.reading.Failure as ReadFailure
import agency.android.client.reading.Reading
import agency.android.client.pairing.PairingStatus
import agency.android.inbox.*
import agency.android.inbox.item.ItemDraft

internal enum class HostProblem {
    ADDRESS, SIGN_IN, KEPT_SIGN_IN, CONNECTION, UPDATE_APP, UPDATE_NODE, HARDWARE, ENROLLMENT, ACCOUNT_CHANGED, LABEL, SAVED_DECISIONS, DECISION_NOT_KEPT, TALK_DISCARD,
}

/** The problems that say a kept sign-in is of no use any more, as against a home that could not be reached for now. */
internal val SIGN_IN_ENDED = setOf(HostProblem.SIGN_IN, HostProblem.KEPT_SIGN_IN, HostProblem.ACCOUNT_CHANGED)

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

/** The cause a failed host read keeps: the host's problem only, never the node's words or the exception it came from. */
private class HostReadFailed(val problem: HostProblem) : Exception(problem.name)

/** A read that failed with [problem]. */
internal fun hostReadFailure(problem: HostProblem): Reading<Nothing, Nothing> =
    Reading.Unreadable(listOf(ReadFailure(problem.name, cause = HostReadFailed(problem))))

/** Why a read failed, when it is a failure [hostReadFailure] made. */
internal val Reading<*, *>.hostProblem: HostProblem? get() =
    (this as? Reading.Unreadable)?.failures?.firstNotNullOfOrNull { (it.cause as? HostReadFailed)?.problem }

/** This device's pairing with the account's org: being read, failed, or the node's answer. */
internal typealias EnrollmentRead = Reading<PairingStatus, Nothing>

internal data class HostState(
    val address: String? = null, val busy: Boolean = false, val problem: HostProblem? = null,
    val read: InboxReading = Reading.Loading, val org: String? = null,
    /** Why the last read of the inbox failed, until a later one succeeds. What was read before it stays in [read]. */
    val readProblem: HostProblem? = null,
    /** A read the person asked for is under way: the list shows that it is read. */
    val isReadAsked: Boolean = false,
    /** Null when no pairing applies: not signed in, a guest, or no org. */
    val enrollment: EnrollmentRead? = null,
    val list: InboxListState = InboxListState(), val selected: String? = null,
    /** The request a tapped notice named that the inbox did not hold, until the person opens something in the inbox. */
    val namedMissing: agency.android.app.notices.NoticeTarget.Request? = null,
    /** What a tap on a notice asks the inbox to list, until the inbox that keeps its own conditions has taken it. */
    val askedConditions: InboxConditions? = null,
    val drafts: Map<RequestKey, ItemDraft> = emptyMap(),
    val decisions: HostDecisions? = null, val canTalk: Boolean = false,
    val messages: agency.android.app.talk.host.HostMessages? = null,
    val organizations: agency.android.app.admission.OrganizationHomeNode? = null,
    /** What the node says of itself, for a member whose node can say it. */
    val nodeFacts: agency.android.app.admission.NodeFactsHomeNode? = null,
    /** The libraries of a request's page from the home node, for a member whose node can give them; none for a guest. */
    val pageLibraries: agency.android.inbox.item.explanation.PageLibraryReader? = null,
    /** The account's devices as the admitted node lists them, for a member (the read the pairing makes); none for a guest. */
    val devices: (() -> agency.android.client.pairing.DeviceList)? = null,
    /** The browsers and apps the admitted node sends notices to, for a member whose node can say it; none for a guest. */
    val destinations: (() -> agency.android.client.notices.DestinationList)? = null,
    /** The plugins the admitted node can run and the switch of each, for a member whose node can say them; none for a guest. */
    val plugins: agency.android.app.admission.PluginsHomeNode? = null,
    /** The claim links and waiting claims of the admitted node, for a member whose node can give them (the owner's alone); none for a guest. */
    val claims: agency.android.app.admission.SeatClaimsHomeNode? = null,
    /** The node's own measurements of itself, for a member whose node can give them (the owner's alone: a node may still refuse); none for a guest. */
    val metrics: agency.android.app.admission.MetricsHomeNode? = null,
    val recoveryAddress: String? = null, val disconnecting: Boolean = false,
    /** The kept home the app is connecting to by itself, or could not connect to; none for a connection the person asked for. */
    val keptAddress: String? = null,
)
