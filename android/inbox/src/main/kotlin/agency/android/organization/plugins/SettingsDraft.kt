package agency.android.organization.plugins

import agency.android.client.organization.plugins.AttachInput
import agency.android.client.organization.plugins.HeldAttachment
import agency.android.client.organization.plugins.PluginLimit

private const val MARK = "mark"
private const val NOTIFY = "notify"
private const val REQUEST = "request"
private val SET_HERE = listOf(MARK, NOTIFY, REQUEST)
private val OFFERED = listOf(3_600L, 86_400L)

/**
 * What the owner changes of a plugin on a unit: how often it is read, the limits of its rules, and what a broken rule does (the unit marked in the tree, a notice, a request in the
 * inbox). What the attachment holds besides is sent again as it came, so that a save drops nothing, and its words of `onBroken` this app does not know are kept.
 */
internal data class SettingsDraft(val held: HeldAttachment, val everySeconds: Long = held.everySeconds, val marks: Boolean = MARK in held.onBroken,
    val notifies: Boolean = NOTIFY in held.onBroken, val requests: Boolean = REQUEST in held.onBroken, val limits: List<PluginLimit> = held.limits) {
    /** The intervals to choose from: one hour and one day, and the current one besides when it is neither, so that a value set elsewhere is not lost by choosing. */
    val intervals: List<Long> = (OFFERED + held.everySeconds).distinct().sorted()

    /** The attachment to send: what was chosen, and the rest as the node gave it. */
    fun input(): AttachInput {
        val chosen = listOfNotNull(MARK.takeIf { marks }, NOTIFY.takeIf { notifies }, REQUEST.takeIf { requests })
        return AttachInput(everySeconds, chosen + held.onBroken.filterNot { it in SET_HERE }, limits, held.settings)
    }
}
