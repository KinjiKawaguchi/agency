package agency.android.client.organization.plugins

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/**
 * A refusal for not being the owner (403) belongs to this org and admission and ends the asks for it; a 404 is the answer for this unit (a node without plugins,
 * or a unit its definition does not have) and ends nothing for the other units.
 */
internal class UnitPluginsClient(viewer: Me, private val get: (String) -> NodeResponse) : UnitPlugins {
    private val allowed = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String, unit: String, lang: String): PluginsRead = try {
        requireNode(lang in LANGUAGES, Failure.INVALID_INPUT)
        val orgId = pathId(org)
        val unitId = pathId(unit)
        if (!allowed || orgId !in orgs || orgId in denied.get()) PluginsRead.Denied else answer(orgId, unitId, lang)
    } catch (failure: NodeFailure) { PluginsRead.Failed(failure.reason) }

    private fun answer(org: String, unit: String, lang: String): PluginsRead {
        val response = get("/api/orgs/$org/units/$unit/plugins?lang=$lang")
        return when (response.status) {
            403 -> { denied.updateAndGet { it + org }; PluginsRead.Denied }
            404 -> PluginsRead.Denied
            in 300..399, 401 -> PluginsRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> PluginsRead.Ready(readPlugins(response.body, org, unit))
            else -> PluginsRead.Failed(Failure.REJECTED)
        }
    }

    private companion object { val LANGUAGES = setOf("ja", "en") }
}
