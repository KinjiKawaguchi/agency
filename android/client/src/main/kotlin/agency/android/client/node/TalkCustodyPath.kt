package agency.android.client.node

private val TALK_CUSTODY_PATH = Regex("/api/orgs/$ID_PATTERN/teams/$ID_PATTERN/talk-custody")

/** The path who may write to a team's agents is asked on, built from two ids that are checked as path parts. */
internal fun talkCustodyPath(org: String, team: String): String = "/api/orgs/${pathId(org)}/teams/${pathId(team)}/talk-custody"

/** Whether `path` is exactly that form: a query, an extra segment, an escape or a dot segment make it another path. */
internal fun isTalkCustodyPath(path: String): Boolean = TALK_CUSTODY_PATH.matches(path)
