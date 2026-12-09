package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.GoodWhen
import java.time.LocalDate
import org.junit.Assert.*
import org.junit.Test

/** The movement and the chart's scale are the web's (`movement.ts`, `trends/series.ts`). */
class OutcomeModelTest {
    @Test fun aRiseIsBetterWhereHigherIsGoodAndWorseWhereLowerIsGood() {
        assertEquals(Movement(Direction.ROSE, Quality.BETTER), movementOf(1.0, 2.0, GoodWhen.HIGHER))
        assertEquals(Movement(Direction.ROSE, Quality.WORSE), movementOf(1.0, 2.0, GoodWhen.LOWER))
        assertEquals(Movement(Direction.FELL, Quality.WORSE), movementOf(2.0, 1.0, GoodWhen.HIGHER))
        assertEquals(Movement(Direction.FELL, Quality.BETTER), movementOf(2.0, 1.0, GoodWhen.LOWER))
    }

    @Test fun aMovementIsNotCalledBetterOrWorseWhenTheNodeDidNotSayWhichWayIsGood() {
        assertEquals(Movement(Direction.ROSE, null), movementOf(1.0, 2.0, null))
        assertEquals(Movement(Direction.FELL, null), movementOf(2.0, 1.0, null))
    }

    @Test fun noChangeHasNoQualityEvenWhenItIsOnlyWrittenAsNoChange() {
        assertEquals(Movement(Direction.UNCHANGED, null), movementOf(2.0, 2.0, GoodWhen.HIGHER))
        assertEquals(Movement(Direction.UNCHANGED, null), movementOf(2.0, 2.001, GoodWhen.HIGHER, isNoChange = true))
    }

    @Test fun theDaysEndAtTheLastDayOldestFirst() {
        val days = daysEnding(LocalDate.parse("2026-03-02"), 4)
        assertEquals(listOf("2026-02-27", "2026-02-28", "2026-03-01", "2026-03-02"), days.map { it.toString() })
        assertEquals(listOf(LocalDate.parse("2026-11-24")), daysEnding(LocalDate.parse("2026-11-24"), 1))
    }

    @Test fun theTopOfTheAxisIsOneTwoOrFiveTimesAPowerOfTen() {
        assertEquals(1.0, niceMax(0.0), 0.0)
        assertEquals(1.0, niceMax(-3.0), 0.0)
        assertEquals(1.0, niceMax(Double.NaN), 0.0)
        assertEquals(2.0, niceMax(1.5), 0.0)
        assertEquals(5.0, niceMax(3.0), 0.0)
        assertEquals(10.0, niceMax(7.0), 0.0)
        assertEquals(1_000.0, niceMax(1_000.0), 0.0)
        assertEquals(2_000_000.0, niceMax(1_350_000.0), 0.0)
        assertEquals(0.05, niceMax(0.041), 1e-12)
    }

    @Test fun aDayIsCentredInItsSlot() {
        assertEquals(0.5f, centreOf(0, 1), 0f)
        assertEquals(0.25f, centreOf(0, 2), 0f)
        assertEquals(0.75f, centreOf(1, 2), 0f)
    }
}
