package agency.android.client.node

private val KPI_PATH = Regex("/api/orgs/$ID_PATTERN/kpis")

/** The path a KPI is added to an org on, built from an id that is checked as a path part. */
internal fun kpiWritePath(org: String): String = "/api/orgs/${pathId(org)}/kpis"

/** Whether `path` is exactly the form a KPI is added on: a query, an extra segment, an escape or a dot segment make it another path. */
internal fun isKpiWritePath(path: String): Boolean = KPI_PATH.matches(path)
