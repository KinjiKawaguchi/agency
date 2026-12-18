package agency.android.client.node

private val OBSERVATION_PATH = Regex("/api/orgs/$ID_PATTERN/outcomes/observations")

/** The one path a number of a KPI is entered on, built from an org id that is checked as a path part. */
internal fun observationPath(org: String): String = "/api/orgs/${pathId(org)}/outcomes/observations"

/** Whether `path` is exactly that form: a query, an extra segment, an escape or a dot segment make it another path. POST is sent for no other. */
internal fun isObservationPath(path: String): Boolean = OBSERVATION_PATH.matches(path)
