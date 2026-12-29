package agency.android.client.node

/** One write the app makes: its method, and the exact form of the path it is sent to. */
internal class WriteRoute(val method: HttpMethod, val isPath: (String) -> Boolean)

private const val TEAM_PATH = "/api/orgs/$ID_PATTERN/teams/$ID_PATTERN"

private fun exactly(path: String): (String) -> Boolean = { it == path }

private fun form(pattern: String): (String) -> Boolean = Regex(pattern).let { regex -> { regex.matches(it) } }

/**
 * Every write the app makes, and no other: the transport opens a connection for a POST, a PUT or a DELETE only to a method and a path that a line of this list names. A write client
 * checks its own path as well; this list is the rule that holds when it does not, so a write client that is added has a line here or is refused. Each path is matched as a whole, so that a query,
 * an extra segment, an escape or a dot segment make it another path.
 */
internal val WRITE_ROUTES: List<WriteRoute> = listOf(
    // The sign-in code redeemed for the credential of the home node (signin).
    WriteRoute(HttpMethod.POST, exactly("/app/redeem")),
    // The device's own request to be added, and the account's signed changes of its devices (pairing).
    WriteRoute(HttpMethod.POST, exactly("/api/devices/requests")),
    WriteRoute(HttpMethod.POST, exactly("/api/devices/changes")),
    // A plugin turned on or off, and attached to a unit, set and detached (organization.plugins).
    WriteRoute(HttpMethod.POST, ::isPluginSwitchPath),
    WriteRoute(HttpMethod.PUT, ::isPluginWritePath),
    WriteRoute(HttpMethod.DELETE, ::isPluginWritePath),
    // A unit's target set, changed or taken out by the owner, held for the root key (organization.targets).
    WriteRoute(HttpMethod.POST, ::isTargetSetPath),
    WriteRoute(HttpMethod.POST, ::isTargetClearPath),
    // A new KPI of an org, asked by the owner and held for the root key (organization.kpis).
    WriteRoute(HttpMethod.POST, ::isKpiWritePath),
    // Who may write to a team's agents, asked by the owner and held for the root key (organization.custody).
    WriteRoute(HttpMethod.POST, ::isTalkCustodyPath),
    // A number of a KPI entered for a day (organization.outcomes).
    WriteRoute(HttpMethod.POST, ::isObservationPath),
    // A seat's claim link made, and a waiting claim confirmed or refused by the owner (organization.claims).
    WriteRoute(HttpMethod.POST, ::isClaimLinkPath),
    WriteRoute(HttpMethod.POST, ::isClaimConfirmPath),
    WriteRoute(HttpMethod.POST, ::isClaimRejectPath),
    // A signed decision (inbox) and a signed message of a talk (talk).
    WriteRoute(HttpMethod.POST, form("$TEAM_PATH/envelopes")),
    WriteRoute(HttpMethod.POST, form("$TEAM_PATH/messages")),
    // The search of the talks, and the read mark of one (talk).
    WriteRoute(HttpMethod.POST, exactly("/api/conversations/search")),
    WriteRoute(HttpMethod.POST, form("$TEAM_PATH/conversations/$TALK_WITH_PATTERN/read")),
)

/**
 * What the transport checks before it opens a connection, so that nothing of a request that fails it is sent: the path is one of this origin (it starts with one `/`, never names a host),
 * a body goes with a POST and a PUT and with no other method, and a method that writes is one of [WRITE_ROUTES] for that path. The refusal is [Failure.INVALID_INPUT].
 */
internal fun requireSendable(method: HttpMethod, path: String, body: String?) {
    requireNode(path.startsWith("/") && !path.startsWith("//"), Failure.INVALID_INPUT)
    requireNode((body != null) == (method == HttpMethod.POST || method == HttpMethod.PUT), Failure.INVALID_INPUT)
    requireNode(method == HttpMethod.GET || WRITE_ROUTES.any { it.method == method && it.isPath(path) }, Failure.INVALID_INPUT)
}
