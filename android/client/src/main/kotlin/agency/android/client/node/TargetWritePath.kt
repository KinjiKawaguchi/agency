package agency.android.client.node

private val TARGET_SET_PATH = Regex("/api/orgs/$ID_PATTERN/units/$ID_PATTERN/targets")
private val TARGET_CLEAR_PATH = Regex("/api/orgs/$ID_PATTERN/units/$ID_PATTERN/targets/clear")

/** The path a unit's target is set on (`isClear` false) or taken out on, built from two ids that are checked as path parts. */
internal fun targetWritePath(org: String, unit: String, isClear: Boolean): String =
    "/api/orgs/${pathId(org)}/units/${pathId(unit)}/targets" + if (isClear) "/clear" else ""

/** Whether `path` is exactly the form a target is set on: a query, an extra segment, an escape or a dot segment make it another path. */
internal fun isTargetSetPath(path: String): Boolean = TARGET_SET_PATH.matches(path)

/** Whether `path` is exactly the form a target is taken out on. */
internal fun isTargetClearPath(path: String): Boolean = TARGET_CLEAR_PATH.matches(path)
