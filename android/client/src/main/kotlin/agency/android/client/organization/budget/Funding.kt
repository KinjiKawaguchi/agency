package agency.android.client.organization.budget

/**
 * The owner's funding, as the Budget tab reads it from the admitted home node only (docs/protocol.md, "The owner's view:
 * `GET /api/funding`" and "Progress"). Nothing here works out a window, a pace or a sameness: the home node did.
 */
interface FundingReads {
    /** Whether the node shows its owner's funding at all (`GET /api/funding`): asked only where the node does not list `orgProgress`. */
    fun access(): BudgetRead<Unit>

    /** The funding overview and the home node's thresholds of `GET /api/orgs/<org>/progress?days=7` (capability `orgProgress`). */
    fun org(org: String): BudgetRead<BudgetFunding>

    /** Whether the node lists `orgProgress`, so that a screen can say it does not offer the read rather than show nothing. */
    val offersOrgProgress: Boolean
}

/** Only the progress fields the Budget tab reads; no delivery figure stands in for a budget. */
data class BudgetFunding(val nodes: List<NodeFunding>, val thresholds: List<FundingThreshold>)

/**
 * One node of the account's orgs, the home node first. `label` is the home node's name for it, never the node's own.
 * Exactly one node of an answer is the home node.
 */
data class NodeFunding(val origin: String, val label: String, val isHome: Boolean, val state: NodeFundingState)

sealed interface NodeFundingState {
    /** The node answered, with its sources (possibly none). */
    data class Read(val sources: List<FundingSource>) : NodeFundingState
    /** The node does not show its funding to this account; why is not said. */
    data object NotShown : NodeFundingState
    /** The node does not offer the read; `release` is the release it names. */
    data class NotOffered(val release: String) : NodeFundingState
    /** Nothing to show: the home node could not read it. The home node's reason is not kept, no screen says it. */
    data object Unreachable : NodeFundingState
}

enum class FundingKind(internal val wire: String) { SUBSCRIPTION("subscription"), API_KEY("apiKey") }

/** `sameAs` is the home node's word that these other sources report the same account: a screen says so and nothing acts on it. */
data class FundingSource(val id: String, val label: String, val kind: FundingKind, val windows: List<UsageWindow>,
    val readAt: String?, val sameAs: List<SameSource>)

data class SameSource(val origin: String, val source: String)

enum class WindowName(internal val wire: String, internal val hours: Int) { FIVE_HOUR("fiveHour", 5), SEVEN_DAY("sevenDay", 168) }

/** `utilization` is a whole percent (it may pass 100); `forecast` is the home node's word on where the window is going. */
data class UsageWindow(val name: WindowName, val utilization: Int, val resetsAt: String, val forecast: WindowForecast?)

enum class ForecastStatus(internal val wire: String) { UNUSED("unused"), ON_PACE("onPace"), WILL_RUN_OUT("willRunOut") }

data class WindowForecast(val projectedAtReset: Int, val status: ForecastStatus, val fullAt: String?, val hasPace: Boolean?)

/** Where the home node puts the line to watch on one of its own sources' weekly window, a whole percent from 1 to 100. */
data class FundingThreshold(val source: String, val sevenDayThreshold: Int)
