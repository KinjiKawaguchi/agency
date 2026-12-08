package agency.android.client.organization.plugins

import agency.android.client.node.Failure

/** The node's plugins and where each is attached (`GET /api/plugins`), the owner's alone. */
fun interface UnitPluginSpecs { fun read(): SpecsRead }
sealed interface SpecsRead {
    data class Ready(val plugins: List<PluginSpec>) : SpecsRead
    data object Denied : SpecsRead
    data class Failed(val reason: Failure) : SpecsRead
}

/** An available plugin. `isAttachable`: it is on and every setting it takes has a default, so it can be attached with none typed. */
data class PluginSpec(val id: String, val label: String, val reads: String, val isAttachable: Boolean, val attachedTo: List<UnitRef>)
data class UnitRef(val org: String, val unit: String)
