package agency.android.organization

import agency.android.client.organization.*
import org.junit.Assert.*
import org.junit.Test
import kotlin.random.Random

class UnitTreeTest {
    @Test fun preservesSiblingOrderWhileShowingEachBranchTogether() {
        val tree = UnitTree(listOf(unit("root"), unit("second", "root"), unit("first", "root"), unit("leaf", "second")))
        assertEquals(listOf("root", "second", "leaf", "first"), tree.rows().filterIsInstance<UnitRow.Unit>().map { it.id })
        assertEquals(listOf(0, 1, 2, 1), tree.rows().map { it.depth })
    }
    @Test fun foldingHidesOnlyTheNamedBranchAndDoesNotEraseItsPage() {
        val tree = UnitTree(listOf(unit("root")) + (0 until 30).map { unit("child-$it", "root") } + unit("other"))
        assertEquals(listOf("root", "other"), tree.rows(setOf("root")).filterIsInstance<UnitRow.Unit>().map { it.id })
        assertEquals(32, tree.rows(limits = mapOf("root" to 40)).size)
        assertFalse((tree.rows(setOf("root")).first() as UnitRow.Unit).open)
        assertFalse((tree.rows().last() as UnitRow.Unit).hasChildren)
    }
    @Test fun threeHundredChildrenAreShownTwentyAtATime() {
        val tree = UnitTree(listOf(unit("root")) + (0 until 300).map { unit("child-$it", "root") })
        val first = tree.rows()
        assertEquals(21, first.filterIsInstance<UnitRow.Unit>().size)
        assertEquals(UnitRow.More("root", 1, 280), first.last())
        assertEquals(UnitRow.More("root", 1, 260), tree.rows(limits = mapOf("root" to 40)).last())
        assertEquals(301, tree.rows(limits = mapOf("root" to 300)).size)
        assertTrue(tree.rows(limits = mapOf("root" to 300)).none { it is UnitRow.More })
    }
    @Test fun aHundredLevelsKeepTheNearestThreeAncestorsAndTheHiddenPath() {
        val tree = UnitTree((0 until 100).map { unit("level-$it", if (it == 0) null else "level-${it - 1}") })
        assertEquals(100, tree.rows().size)
        val stack = tree.ancestors("level-99")
        assertEquals(listOf("level-96", "level-97", "level-98"), stack.shown.map { it.id })
        assertEquals(96, stack.hidden.size)
        assertEquals("level-95", stack.hidden.last().id)
        assertEquals("level-99", tree.ancestors("level-99", includeSelf = true).shown.last().id)
        assertTrue(tree.ancestors("level-0").shown.isEmpty())
    }
    @Test fun indentationSlidesWithTheReadRowAndNeverRunsOffThePane() {
        assertEquals(16, indentFor(100, 100))
        assertEquals(0, indentFor(1, 100))
        assertEquals(112, indentFor(100, 1))
        assertEquals(32, indentFor(2, 0))
    }
    /** 100 seeded parent-first trees of 1..100 units retain all ids once and each parent above its descendants. */
    @Test fun generatedTreesKeepEveryUnitOnceAndEveryParentBeforeItsChildren() {
        val random = Random(2236)
        repeat(100) {
            val units = (0 until random.nextInt(1, 101)).map { index ->
                unit("u-$index", if (index == 0 || random.nextBoolean()) null else "u-${random.nextInt(index)}")
            }
            val rows = UnitTree(units).rows(limits = units.associate { it.id to 100 }).filterIsInstance<UnitRow.Unit>()
            assertEquals(units.map { it.id }.toSet(), rows.map { it.id }.toSet())
            assertEquals(units.size, rows.size)
            val order = rows.mapIndexed { index, row -> row.id to index }.toMap()
            units.filter { it.parent != null }.forEach { assertTrue(order.getValue(it.parent!!) < order.getValue(it.id)) }
        }
    }
}

internal fun unit(id: String, parent: String? = null) = ChartUnit(id, id, parent, null, null, ChartHolds(0, 0), null, null)
internal fun chart(org: String = "acme", units: List<ChartUnit> = listOf(unit("Product"), unit("App", "Product"))) =
    OrganizationChart(org, org, 1, 2, null, null, units, emptyList())
