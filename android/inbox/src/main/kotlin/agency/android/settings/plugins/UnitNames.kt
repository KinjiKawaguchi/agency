package agency.android.settings.plugins

import agency.android.client.node.NodeFailure
import agency.android.client.organization.ChartRead
import agency.android.client.organization.Organizations
import agency.android.client.text.shownLabel
import androidx.compose.runtime.*
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The names of the orgs and of their units, as far as they were read: a unit a chart did not give is not here, and is drawn by its id. */
class UnitNames(val orgNames: Map<String, String>, val units: Map<String, Map<String, String>>) {
    /** The unit as the owner named it, or its id where the chart could not be read or does not name it; the org's name before it where `withOrg`. */
    fun label(org: String, unit: String, withOrg: Boolean): String {
        val name = units[org]?.get(unit) ?: unit
        return if (withOrg) "${orgNames[org] ?: org} / $name" else name
    }
}

private const val MOST_NAME = 200

private fun shown(text: String): String = shownLabel(text).let { if (it.codePointCount(0, it.length) > MOST_NAME) it.substring(0, it.offsetByCodePoints(0, MOST_NAME)) else it }

/**
 * The charts of the orgs a plugin is attached in, read once each, only for the orgs the account lists, and only when the pane is open. A chart that is refused or could not be read gives no names:
 * the unit is drawn by its id, and that is never a reason to leave the plugins out. The names belong to `load`: another one starts afresh.
 */
@Composable
fun rememberUnitNames(orgs: Set<String>, load: () -> Organizations?, reads: CoroutineContext = Dispatchers.IO): UnitNames {
    var names by remember(load, orgs) { mutableStateOf(UnitNames(emptyMap(), emptyMap())) }
    LaunchedEffect(load, orgs) { names = withContext(reads) { readUnitNames(orgs, load) } }
    return names
}

internal fun readUnitNames(orgs: Set<String>, load: () -> Organizations?): UnitNames = try {
    val organizations = load()
    if (organizations == null) UnitNames(emptyMap(), emptyMap()) else {
        val listed = organizations.organizations.associate { it.id to shown(it.label) }
        val units = orgs.filter { it in listed }.associateWith { org ->
            ((organizations.chart(org) as? ChartRead.Ready)?.chart?.units).orEmpty().associate { it.id to shown(it.label) }
        }
        UnitNames(listed, units)
    }
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (_: NodeFailure) {
    UnitNames(emptyMap(), emptyMap())
}
