package agency.android.organization.plugins

import agency.android.client.organization.plugins.AttachInput
import agency.android.client.organization.plugins.HeldAttachment

private const val MARK = "mark"
private val OFFERED = listOf(3_600L, 86_400L)

/**
 * What the owner changes of a plugin on a unit: how often it is read, and whether a broken rule marks the unit in the tree. What the attachment holds besides is sent again as it
 * came, so that a save drops nothing, and its words of `onBroken` this app does not know are kept.
 */
internal data class SettingsDraft(val held: HeldAttachment, val everySeconds: Long = held.everySeconds, val marks: Boolean = MARK in held.onBroken) {
    /** The intervals to choose from: one hour and one day, and the current one besides when it is neither, so that a value set elsewhere is not lost by choosing. */
    val intervals: List<Long> = (OFFERED + held.everySeconds).distinct().sorted()

    /** The attachment to send: the two changed, and the rest as the node gave it. */
    fun input() = AttachInput(everySeconds, (if (marks) listOf(MARK) else emptyList()) + held.onBroken.filter { it != MARK }, held.limits, held.settings)
}
