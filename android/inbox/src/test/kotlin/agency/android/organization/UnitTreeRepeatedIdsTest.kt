package agency.android.organization

import org.junit.Assert.*
import org.junit.Test
import kotlin.random.Random

class UnitTreeRepeatedIdsTest {
    /** Exercise the view model directly, without the node reader's uniqueness validation. */
    @Test(timeout = 3_000) fun generatedRepeatedIdsAndCyclesVisitEachReachableUnitAtMostOnce() {
        val random = Random(2249)
        repeat(100) { sample ->
            val root = "root-$sample"
            val length = random.nextInt(2, 30)
            val branch = (0 until length).map { index ->
                unit("u-$index", if (index == 0) root else "u-${index - 1}")
            }
            val valid = listOf(unit(root)) + branch
            val cases = listOf(
                valid + unit(root),
                valid + unit(root, root),
                valid + unit(root, branch.last().id),
                valid + branch[random.nextInt(length)],
                valid + listOf(unit("hidden-a", "hidden-b"), unit("hidden-b", "hidden-a")),
                listOf(unit("hidden-a", "hidden-b"), unit("hidden-b", "hidden-a")),
            )
            for (input in cases) {
                val rows = UnitTree(input).rows(limits = input.associate { it.id to 100 })
                    .filterIsInstance<UnitRow.Unit>()
                val ids = rows.map { it.id }
                assertEquals("case $input", ids.distinct(), ids)
                val expected = if (input.first().id == root) valid.map { it.id } else emptyList()
                assertEquals(expected, ids)
                assertTrue(rows.all { it.depth < input.map { item -> item.id }.distinct().size })
            }
        }
    }
}
