package agency.android.organization.outcomes

import agency.android.client.organization.outcomes.GoodWhen
import java.time.LocalDate

internal enum class Direction { ROSE, FELL, UNCHANGED }

/** Better or worse by the KPI's `goodWhen`; none when the node did not say, or said something this app does not know: it is not coloured. */
internal enum class Quality { BETTER, WORSE }

internal data class Movement(val direction: Direction, val quality: Quality?)

/** How a number moved from a baseline to a later one, as the web's `movementOf`. It says nothing of why. */
internal fun movementOf(from: Double, to: Double, goodWhen: GoodWhen?, isNoChange: Boolean = false): Movement {
    val direction = when {
        isNoChange || to == from -> Direction.UNCHANGED
        to > from -> Direction.ROSE
        else -> Direction.FELL
    }
    if (direction == Direction.UNCHANGED || goodWhen == null) return Movement(direction, null)
    val isGood = (direction == Direction.ROSE) == (goodWhen == GoodWhen.HIGHER)
    return Movement(direction, if (isGood) Quality.BETTER else Quality.WORSE)
}

/** The `days` calendar days that end at `last`, oldest first. */
internal fun daysEnding(last: LocalDate, days: Int): List<LocalDate> = (days - 1 downTo 0).map { last.minusDays(it.toLong()) }

/** The smallest of 1, 2, 5 times a power of ten that is at least `value`; 1 for nothing, so an empty chart still has an axis. */
internal fun niceMax(value: Double): Double {
    if (!(value > 0)) return 1.0
    val magnitude = Math.pow(10.0, Math.floor(Math.log10(value)))
    val step = listOf(1.0, 2.0, 5.0, 10.0).first { it * magnitude >= value }
    return step * magnitude
}

/** Where a day sits across the plot as a share of its width: the centre of its slot. */
internal fun centreOf(index: Int, count: Int): Float = (index + 0.5f) / count
