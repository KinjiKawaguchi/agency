package agency.android.organization

import agency.android.client.organization.*
import agency.android.client.reading.*

internal sealed interface TreeLine {
    val org: OrganizationRef
    val key: String
    data class Header(override val org: OrganizationRef) : TreeLine { override val key = "${org.id}:header" }
    data class Notice(override val org: OrganizationRef, val read: OrganizationBranchRead) : TreeLine {
        override val key = "${org.id}:notice"
    }
    data class Node(override val org: OrganizationRef, val tree: UnitTree, val unit: ChartUnit, val row: UnitRow.Unit) : TreeLine {
        override val key = "${org.id}:unit:${unit.id}"
    }
    data class More(override val org: OrganizationRef, val tree: UnitTree, val row: UnitRow.More) : TreeLine {
        override val key = "${org.id}:more:${row.parent}"
    }
    /** The versions of the org's definition each node holds, under the org's tree; drawn only for an org the node shows it for. */
    data class Convergence(override val org: OrganizationRef) : TreeLine { override val key = "${org.id}:convergence" }
}

internal fun treeLines(branches: List<OrganizationBranch>, folded: Set<TreePosition>, limits: Map<TreePosition, Int>, hasConvergence: Boolean = false): List<TreeLine> =
    branches.flatMap { branch ->
        val answer = (branch.state as? Reading.Complete)?.value
        if (answer == ChartRead.Denied) emptyList()
        else {
            val chart = (answer as? ChartRead.Ready)?.chart
            val convergence = if (hasConvergence && chart != null) listOf(TreeLine.Convergence(branch.org)) else emptyList()
            listOf(TreeLine.Header(branch.org)) + (if (chart == null || chart.units.isEmpty()) listOf(TreeLine.Notice(branch.org, branch.state))
            else {
                val tree = UnitTree(chart.units)
                val byId = chart.units.associateBy { it.id }
                tree.rows(folded.filter { it.org == branch.org.id }.map { it.unit }.toSet(),
                    limits.filterKeys { it.org == branch.org.id }.mapKeys { it.key.unit }).map { row ->
                    when (row) {
                        is UnitRow.Unit -> TreeLine.Node(branch.org, tree, byId.getValue(row.id), row)
                        is UnitRow.More -> TreeLine.More(branch.org, tree, row)
                    }
                }
            }) + convergence
        }
    }

internal fun TreeLine.ancestors(): Ancestors = when (this) {
    is TreeLine.Node -> tree.ancestors(unit.id)
    is TreeLine.More -> tree.ancestors(row.parent, includeSelf = true)
    else -> Ancestors(emptyList(), emptyList())
}
internal fun TreeLine.depth(): Int = when (this) {
    is TreeLine.Node -> row.depth
    is TreeLine.More -> row.depth
    else -> 0
}
