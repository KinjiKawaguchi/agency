package agency.android.organization.budget

import agency.android.client.organization.ChartUnit
import agency.android.client.organization.budget.*
import agency.android.client.organization.state.wireInstant
import java.net.URI
import java.time.Duration
import java.time.Instant

/** A URL's origin as the web's `new URL(value).origin` gives it; a value that is not one is compared as it is. */
internal fun originOf(value: String): String = runCatching {
    val uri = URI(value)
    val scheme = uri.scheme?.lowercase() ?: return value
    val host = uri.host?.lowercase() ?: return value
    val defaultPort = (scheme == "https" && uri.port == 443) || (scheme == "http" && uri.port == 80)
    if (uri.port == -1 || defaultPort) "$scheme://$host" else "$scheme://$host:${uri.port}"
}.getOrDefault(value)

/** The nodes the unit's teams run on, in the node's order (the home node first): another node's funding is not this unit's. */
internal fun nodesFor(funding: BudgetFunding, teams: List<ChartUnit>): List<NodeFunding> {
    val origins = teams.mapNotNull { it.team?.node?.let(::originOf) }.toSet()
    return funding.nodes.filter { originOf(it.origin) in origins }
}

/** The line to watch, only on the home node's own sources: another node's thresholds are its own and are not told. */
internal fun thresholdOf(funding: BudgetFunding, node: NodeFunding, source: String): Int? =
    if (node.isHome) funding.thresholds.find { it.source == source }?.sevenDayThreshold else null

/** A source another node reports the same account as: that node's label and the source's when it was read, else the ids given. */
internal data class SameSubscription(val node: String, val source: String)

internal fun sameAsOf(funding: BudgetFunding, source: FundingSource): List<SameSubscription> = source.sameAs.map { one ->
    val node = funding.nodes.find { it.origin == one.origin }
    val other = (node?.state as? NodeFundingState.Read)?.sources?.find { it.id == one.source }
    SameSubscription(node?.label ?: one.origin, other?.label ?: one.source)
}

/**
 * When the pace so far reaches `percent` of the window, if that comes before the reset, as the web's `reachesAt`: none when
 * it is reached already, when the node did not say the window has a pace, and when its projection stops short of it.
 */
internal fun reachesAt(window: UsageWindow, percent: Int, now: Instant): Instant? {
    val forecast = window.forecast
    if (forecast?.hasPace != true || window.utilization >= percent || forecast.projectedAtReset < percent) return null
    val resetsAt = wireInstant(window.resetsAt) ?: return null
    val length = Duration.ofHours(window.name.hoursOf().toLong()).toMillis()
    val elapsed = (length - (resetsAt.toEpochMilli() - now.toEpochMilli())).coerceIn(0, length)
    return Instant.ofEpochMilli(resetsAt.toEpochMilli() - length + elapsed * percent / window.utilization)
}

private fun WindowName.hoursOf() = when (this) { WindowName.FIVE_HOUR -> 5; WindowName.SEVEN_DAY -> 168 }

/** The one fact of a window's pace, as the web's `PaceFact`. */
internal sealed interface Pace {
    data class Over(val threshold: Int) : Pace
    data class Reaches(val threshold: Int, val at: Instant) : Pace
    data class Full(val at: String) : Pace
    data class Expected(val percent: Int) : Pace
    data object NoPace : Pace
}

/** Past the threshold, when it is reached, when the limit is, what the reset brings, or no pace yet; a full window says none. */
internal fun paceOf(window: UsageWindow, threshold: Int?, now: Instant): Pace? {
    if (threshold != null && window.utilization > threshold) return Pace.Over(threshold)
    if (threshold != null) reachesAt(window, threshold, now)?.let { return Pace.Reaches(threshold, it) }
    val forecast = window.forecast ?: return null
    if (window.utilization >= 100) return null
    forecast.fullAt?.let { return Pace.Full(it) }
    return when (forecast.hasPace) { true -> Pace.Expected(forecast.projectedAtReset); false -> Pace.NoPace; null -> null }
}

/** A reading from before the reset has no forecast to tell. */
internal fun isReset(window: UsageWindow, now: Instant): Boolean = wireInstant(window.resetsAt)?.let { !it.isAfter(now) } ?: true
