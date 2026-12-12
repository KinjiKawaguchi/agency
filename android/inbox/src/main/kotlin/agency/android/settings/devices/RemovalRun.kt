package agency.android.settings.devices

import agency.android.client.node.Failure
import agency.android.client.pairing.DeviceChangeOutcome
import agency.android.client.pairing.DeviceChangeResult
import agency.android.client.pairing.OrgRemoval
import agency.android.client.pairing.RemovalPlan

/** What one org's removal came to. */
sealed interface RemovalStep {
    val org: String

    /** The node took it, and says how far it went ([DeviceChangeOutcome]). The device is gone from that org only when the list read afterwards no longer has it. */
    data class Taken(override val org: String, val outcome: DeviceChangeOutcome, val message: String?) : RemovalStep

    /** The node refused it (a 409 is the root node's refusal), with its status and the reason it gave. */
    data class Refused(override val org: String, val status: Int, val reason: String) : RemovalStep

    /** It was not sent: the sign-in ended or the node could not be reached before the write. */
    data class Failed(override val org: String, val reason: Failure) : RemovalStep

    /** It may have been written and the answer did not come: neither failed nor done. */
    data class NotKnown(override val org: String) : RemovalStep

    /** Nothing was signed or sent for this org: the person cancelled the prompt, or the key could not sign. */
    data class NotSigned(override val org: String) : RemovalStep
}

/**
 * The removal of one device from every org this app can sign in, one signed change per org and one prompt per change, in the order the node lists the orgs. It goes on to the next org
 * only after the node took the change for the one before; anything else stops it, and the orgs after it are not tried. A change is sent once: the run has no way to put the org it has
 * just tried back in the queue, so a change that ended [RemovalStep.NotKnown] is never sent again by the run. The constructor is private and there is no copy: a run is made only by [of] and
 * by its own steps, which is what keeps that true. What happened is found out by reading the device list again
 * ([needsListRead]): a new plan from that list names the orgs that still list the device, and the person starts again from it.
 */
class RemovalRun private constructor(private val queue: List<OrgRemoval>, val steps: List<RemovalStep>, private val isStopped: Boolean) {
    /** The org to sign and send the next change for, or none when the run is over. */
    val next: OrgRemoval? = if (isStopped) null else queue.firstOrNull()

    /** Whether the run is over: it was stopped, or every org was done. */
    val isOver: Boolean = next == null

    /** Whether the device list has to be read again to know where the device stands: something was sent, so the node may have changed it. */
    val needsListRead: Boolean = steps.any { it !is RemovalStep.NotSigned }

    /** What a change the node answered came to. Only a change the node took lets the run go on. */
    fun sent(result: DeviceChangeResult): RemovalRun {
        val org = requireNotNull(next) { "no change is waiting" }.org
        val step = when (result) {
            is DeviceChangeResult.Taken -> RemovalStep.Taken(org, result.outcome, result.message)
            is DeviceChangeResult.Refused -> RemovalStep.Refused(org, result.status, result.reason)
            is DeviceChangeResult.Failed -> RemovalStep.Failed(org, result.reason)
            DeviceChangeResult.NotKnown -> RemovalStep.NotKnown(org)
        }
        return after(step, goOn = step is RemovalStep.Taken)
    }

    /** The change for the next org was not signed: the run stops and nothing was sent for it. */
    fun notSigned(): RemovalRun = after(RemovalStep.NotSigned(requireNotNull(next) { "no change is waiting" }.org), goOn = false)

    private fun after(step: RemovalStep, goOn: Boolean) = RemovalRun(queue.drop(1), steps + step, isStopped = !goOn)

    companion object {
        /** The run for a plan the app may carry out; a plan that is not removable has nothing to run. */
        fun of(plan: RemovalPlan): RemovalRun = RemovalRun(if (plan.isRemovable) plan.signedIn else emptyList(), emptyList(), isStopped = false)
    }
}
