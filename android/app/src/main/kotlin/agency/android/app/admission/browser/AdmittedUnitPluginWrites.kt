package agency.android.app.admission.browser

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.plugins.*

/**
 * A write belongs to the admission it was started under, and a write whose admission changed while it was out is not a failure and not done: it may have taken effect.
 * Before it is sent the admission is checked (a failure then is a failure: nothing was sent); after it, a replaced delegate or a disconnect makes it [PluginWrite.NotKnown].
 * A write the node did not take because the sign-in ended ends the admission.
 */
internal class AdmittedUnitPluginWrites(private val source: UnitPluginWrites, private val boundary: OrganizationReadBoundary) : UnitPluginWrites {
    override val offersRuleActions get() = source.offersRuleActions
    override fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite = admittedWrite { source.attach(org, unit, plugin, input) }
    override fun detach(org: String, unit: String, plugin: String): PluginWrite = admittedWrite { source.detach(org, unit, plugin) }

    private fun admittedWrite(call: () -> PluginWrite): PluginWrite {
        try { boundary.read { } } catch (failure: NodeFailure) { return PluginWrite.Failed(failure.reason) }
        var sent: PluginWrite? = null
        return try {
            boundary.read {
                call().also {
                    sent = it
                    if (it is PluginWrite.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
                }
            }
        } catch (_: NodeFailure) {
            sent?.takeIf { it is PluginWrite.Failed && it.reason == Failure.NOT_ADMITTED } ?: PluginWrite.NotKnown
        }
    }
}
