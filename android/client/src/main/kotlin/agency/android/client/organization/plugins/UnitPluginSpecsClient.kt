package agency.android.client.organization.plugins

import agency.android.client.inbox.Me
import agency.android.client.node.*

/** `GET /api/plugins` for the owner: a guest is not asked, and a 403 or a 404 (a node without plugins) says there is nothing to show. */
internal class UnitPluginSpecsClient(viewer: Me, private val get: (String) -> NodeResponse) : UnitPluginSpecs {
    private val allowed = !viewer.isGuest

    override fun read(): SpecsRead = try {
        if (!allowed) SpecsRead.Denied else {
            val response = get("/api/plugins")
            when (response.status) {
                403, 404 -> SpecsRead.Denied
                in 300..399, 401 -> SpecsRead.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> SpecsRead.Ready(readSpecs(response.body))
                else -> SpecsRead.Failed(Failure.REJECTED)
            }
        }
    } catch (failure: NodeFailure) { SpecsRead.Failed(failure.reason) }
}
