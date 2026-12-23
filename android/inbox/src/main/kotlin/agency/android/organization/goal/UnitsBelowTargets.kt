package agency.android.organization.goal

import agency.android.client.organization.ChartUnit
import agency.android.client.organization.OrganizationChart
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import agency.android.organization.member.Section
import agency.android.organization.member.tappable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag

/** A unit directly in another, and how many of the org's KPIs it has a target of its own for. */
internal data class UnitBelow(val unit: ChartUnit, val targets: Int)

/** The units directly in one, in the order the chart lists them. */
internal fun unitsBelowOf(chart: OrganizationChart, unitId: String): List<UnitBelow> =
    chart.units.filter { it.parent == unitId }
        .map { child -> UnitBelow(child, chart.kpis.count { kpi -> child.targets.any { it.kpi == kpi.id } }) }

/** Each unit below as the way to its targets; nothing for a unit with none below. */
@Composable
internal fun TargetsBelow(units: List<UnitBelow>, words: OrganizationWords, onOpenUnit: (String) -> Unit) {
    if (units.isEmpty()) return
    Section(words.text("goal.below.title")) {
        units.forEach { below ->
            Row(Modifier.fillMaxWidth().tappable { onOpenUnit(below.unit.id) }.testTag("goal-below-${below.unit.id}"),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Text(shownLabel(below.unit.label), color = MaterialTheme.colorScheme.primary)
                Text(countOf(below.targets, words), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

private fun countOf(targets: Int, words: OrganizationWords): String = when (targets) {
    0 -> words.text("goal.below.none")
    1 -> words.text("goal.below.count.one")
    else -> words.text("goal.below.count.many", "count" to targets)
}
