package agency.android.organization

import agency.android.client.organization.ChartUnit

internal const val CHILD_PAGE = 20
/** A place in the tree; `tasksOf` is the name a unit's tasks open narrowed to, when the page was opened from the tasks a member holds. */
internal data class TreePosition(val org: String, val unit: String, val tasksOf: String? = null, val opensTargets: Boolean = false)
internal sealed interface UnitRow {
    val depth: Int
    data class Unit(val id: String, override val depth: Int, val hasChildren: Boolean, val open: Boolean) : UnitRow
    data class More(val parent: String, override val depth: Int, val remaining: Int) : UnitRow
}
internal data class Ancestors(val shown: List<ChartUnit>, val hidden: List<ChartUnit>)

/** The tree uses the validated chart's order; it never derives membership or counts. */
internal class UnitTree(val units: List<ChartUnit>) {
    private val byId = units.associateBy { it.id }
    private val children = units.groupBy { it.parent }

    fun rows(folded: Set<String> = emptySet(), limits: Map<String, Int> = emptyMap()): List<UnitRow> = sequence {
        var pending: List<UnitRow> = children[null].orEmpty().map { row(it.id, 0, folded) }
        var seen = emptySet<String>()
        while (pending.isNotEmpty()) {
            val next = pending.first()
            pending = pending.drop(1)
            // A direct caller may bypass the reader's uniqueness and parent validation.
            if (next is UnitRow.Unit) {
                if (next.id in seen) continue
                seen = seen + next.id
            }
            yield(next)
            if (next is UnitRow.Unit && next.open) {
                val kids = children[next.id].orEmpty()
                val limit = (limits[next.id] ?: CHILD_PAGE).coerceAtLeast(CHILD_PAGE)
                val more = if (kids.size > limit) listOf(UnitRow.More(next.id, next.depth + 1, kids.size - limit)) else emptyList()
                pending = kids.take(limit).map { row(it.id, next.depth + 1, folded) } + more + pending
            }
        }
    }.toList()

    fun ancestors(id: String, includeSelf: Boolean = false): Ancestors {
        var next = if (includeSelf) byId[id] else byId[byId[id]?.parent]
        var path = emptyList<ChartUnit>()
        var seen = emptySet<String>()
        while (next != null && next.id !in seen) {
            path = listOf(next) + path
            seen = seen + next.id
            next = byId[next.parent]
        }
        return Ancestors(path.takeLast(3), path.dropLast(3))
    }

    private fun row(id: String, depth: Int, folded: Set<String>) =
        UnitRow.Unit(id, depth, !children[id].isNullOrEmpty(), id !in folded)
}

/** Slide with the first visible row, keeping shallower rows visible and capping further indentation. */
internal fun indentFor(depth: Int, readingDepth: Int): Int =
    ((depth - (readingDepth - 1).coerceAtLeast(0)) * 16).coerceIn(0, 112)
