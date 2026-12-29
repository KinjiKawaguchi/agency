package agency.android.settings.devices

import agency.android.client.node.NodeFailure
import agency.android.client.pairing.DeviceChangeOutcome
import agency.android.client.pairing.DeviceList
import agency.android.client.pairing.QueuedCount
import agency.android.client.pairing.RemovalPlan
import agency.android.client.pairing.removalPlanOf
import agency.android.client.text.shownLabel
import agency.android.settings.SettingsWords

/** The orgs by their names (their ids where the app has no name), joined. */
internal fun orgsText(orgs: List<String>, names: Map<String, String>, separator: String = ", "): String = orgs.joinToString(separator) { shownLabel(names[it] ?: it) }

/** The orgs said as a list: two joined by the language's word for both, three or more by its separator, never the word repeated. */
internal fun orgsList(orgs: List<String>, names: Map<String, String>, words: SettingsWords): String =
    orgsText(orgs, names, words.text(if (orgs.size <= 2) "devices.remove.joinTwo" else "devices.remove.joinMany"))

/** What the confirmation before a removal says, line by line, in the owner's words (the web's, with the one sentence of the picture about the prompts). */
data class RemovalSheet(
    val title: String, val body: String, val fromOrgs: String?, val stillIn: String?, val counts: List<String>, val authCount: String, val confirm: String, val cancel: String,
)

fun removalSheet(confirm: RemovalConfirm, orgNames: Map<String, String>, words: SettingsWords): RemovalSheet {
    val label = confirm.device.name
    val plan = confirm.plan
    val signedIn = plan.signedIn.map { it.org }
    return RemovalSheet(
        title = words.text("devices.remove.title", "label" to label),
        body = words.text("devices.remove.body", "label" to label, "code" to confirm.pairingCode),
        // The orgs are said only when there is more than one (the web's rule); one is the only place there is.
        fromOrgs = if (plan.orgs.size > 1) words.text("devices.remove.fromOrgs", "orgs" to orgsText(plan.orgs.map { it.org }, orgNames)) else null,
        stillIn = if (plan.unsignedIn.isEmpty()) null else words.text("devices.remove.stillIn", "orgs" to orgsText(plan.unsignedIn, orgNames)),
        counts = confirm.counts?.let { queuedLines(it, label, words) }.orEmpty(),
        // One prompt for each org this app signs in, and the number is said before the first.
        authCount = words.text("devices.remove.authCount", "orgs" to orgsList(signedIn, orgNames, words), "count" to signedIn.size),
        confirm = words.text("devices.remove.buttonFor", "label" to label),
        cancel = words.text("devices.remove.cancel"),
    )
}

/**
 * What the removal costs among the decisions the node holds undelivered, as the web says it: the ones the device signed (the node refuses them once it is removed) and the ones whose signer it
 * did not record; none when the node holds none. When it recorded no signer for any of them, only the total is known. A count may be a floor ("以上") when the node's log is full.
 */
fun queuedLines(count: QueuedCount, label: String, words: SettingsWords): List<String> {
    if (count.total == 0) return emptyList()
    val form = if (count.isAtLeast) "atLeast" else "exact"
    if (count.signedByDevice + count.byOthers == 0) return listOf(words.text("devices.remove.queuedOther.$form", "count" to count.notRecorded, "label" to label))
    return listOfNotNull(
        count.signedByDevice.takeIf { it > 0 }?.let { words.text("devices.remove.signedBy.$form", "count" to it, "label" to label) },
        count.notRecorded.takeIf { it > 0 }?.let { words.text("devices.remove.notRecordedBy.$form", "count" to it, "label" to label) },
    )
}

/** What may be done with a row of the list. */
sealed interface RowAction {
    /** The row has the button 「登録を解除」. */
    data class Remove(val plan: RemovalPlan) : RowAction
    /** The row has no button, and says why. */
    data class Said(val note: String?) : RowAction
}

/**
 * The button of a row, or the line that stands in its place: this app's own row has none (the owner's answer to t945: it is removed from another device); a device that is the only one of an
 * org is not removed from here and the row says so; one this app cannot sign for anywhere says where it stays listed.
 */
fun rowActionOf(row: DeviceRow, list: DeviceList, ownPublicKey: String?, orgNames: Map<String, String>, words: SettingsWords): RowAction {
    if (ownPublicKey == null || row.isThisDevice) return RowAction.Said(null)
    val plan = try { removalPlanOf(list, row.publicKey, ownPublicKey) } catch (_: NodeFailure) { return RowAction.Said(null) }
    return when {
        plan.lastIn.isNotEmpty() -> RowAction.Said(words.text("devices.remove.last", "label" to row.name, "orgs" to orgsText(plan.lastIn, orgNames)))
        !plan.isRemovable -> RowAction.Said(if (plan.unsignedIn.isEmpty()) null else words.text("devices.remove.stillIn", "orgs" to orgsText(plan.unsignedIn, orgNames)))
        else -> RowAction.Remove(plan)
    }
}

/** What a removal came to: the short notice at the foot of the list, and the lines kept under the row. */
data class RemovalReport(val notice: RemovalNotice?, val notes: List<String>)

/**
 * What a removal came to, said from what the node's list says afterwards: a device is gone from an org only when the list read after no longer has it, whatever the answers were. [after] is
 * that list (none when it could not be read: then the notice says only that it is not known). The lines under the row are the root's wait for the owner (the change is held for its
 * signature), the node's own message for a change it queued, the orgs whose removal waits for another prompt after one was cancelled, the orgs this app cannot sign in, and a failure.
 */
fun removalReport(
    label: String, devicePublicKey: String, plan: RemovalPlan, steps: List<RemovalStep>, after: DeviceList?, orgNames: Map<String, String>, words: SettingsWords,
): RemovalReport {
    val stillListed = after?.let { list -> plan.orgs.map { it.org }.filter { org -> list.orgs.any { it.org == org && it.devices.any { device -> device.publicKey == devicePublicKey } } } }
    val gone = stillListed?.let { left -> plan.orgs.map { it.org }.filterNot { it in left } }.orEmpty()
    val taken = steps.filterIsInstance<RemovalStep.Taken>()
    val failure = steps.firstOrNull { it is RemovalStep.Refused || it is RemovalStep.Failed }
    // The root's node took the change but this node learns the new version only when it has caught up: the list read right after can still show the device, and the person is told it is on its way.
    val isHandedOn = taken.any { it.outcome == DeviceChangeOutcome.DELIVERED && stillListed?.contains(it.org) == true }
    val notice = removalNotice(label, plan, steps, stillListed, gone, failure, orgNames, words)
    // An org whose answer was lost and that the list still shows is not known, whatever the notice says of the others (the notice is one value: another org's result can take its place).
    val isLostAndListed = stillListed != null && steps.any { it is RemovalStep.NotKnown && it.org in stillListed }
    val notKnownText = words.text("devices.remove.notKnown")
    val notes = buildList {
        if (taken.any { it.outcome == DeviceChangeOutcome.PENDING }) add(words.text("devices.remove.pendingRoot"))
        taken.filter { it.outcome == DeviceChangeOutcome.QUEUED }.mapNotNull { it.message?.let(::shownLabel) }.filter { it.isNotEmpty() }.distinct().forEach { add(it) }
        if (steps.any { it is RemovalStep.NotSigned } && taken.isNotEmpty()) {
            val waiting = plan.signedIn.map { it.org }.filter { org -> stillListed?.contains(org) ?: (taken.none { it.org == org }) }
            if (waiting.isNotEmpty()) add(words.text("devices.remove.waitingFor", "orgs" to orgsText(waiting, orgNames)))
        }
        if (plan.unsignedIn.isNotEmpty()) add(words.text("devices.remove.stillIn", "orgs" to orgsText(plan.unsignedIn, orgNames)))
        if (isHandedOn) add(words.text("devices.remove.handedOn"))
        if (isLostAndListed && notice?.text != notKnownText) add(notKnownText)
        if (failure != null) add(words.text("devices.remove.failed") + ((failure as? RemovalStep.Refused)?.reason?.takeIf { it.isNotEmpty() }?.let { " " + shownLabel(it) }.orEmpty()))
    }
    return RemovalReport(notice, notes.distinct())
}

/**
 * The notice at the foot of the list, from where the list read afterwards still has the device ([stillListed], none when it could not be read). A change that may have been written, whose answer
 * did not come or after which the list could not be read, is said as not known, never as removed: the list is read again, and shows where the device stands now.
 */
private fun removalNotice(
    label: String, plan: RemovalPlan, steps: List<RemovalStep>, stillListed: List<String>?, gone: List<String>, failure: RemovalStep?, orgNames: Map<String, String>, words: SettingsWords,
): RemovalNotice? {
    val mayHaveBeenWritten = steps.any { it is RemovalStep.Taken || it is RemovalStep.NotKnown }
    return when {
        stillListed == null -> if (mayHaveBeenWritten) RemovalNotice(words.text("devices.remove.notKnown")) else null
        stillListed.isEmpty() && plan.unsignedIn.isEmpty() -> RemovalNotice(words.text("devices.remove.removed", "label" to label))
        gone.isNotEmpty() -> RemovalNotice(words.text("devices.remove.removedFrom", "label" to label, "orgs" to orgsText(gone, orgNames)))
        failure != null -> RemovalNotice(words.text("devices.remove.failed"), isError = true)
        steps.any { it is RemovalStep.NotKnown } -> RemovalNotice(words.text("devices.remove.notKnown"))
        else -> null
    }
}
