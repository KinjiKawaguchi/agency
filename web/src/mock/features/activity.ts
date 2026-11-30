import { activityFor, MAX_EVENTS } from '../activity.ts'
import { failure, json, type MockFeature } from './feature.ts'

/** The activity feed of a team (`GET /api/orgs/{org}/teams/{team}/activity`, the live screen): a made-up one that goes on for ever and is the same for a given moment. */
export interface ActivityOptions {
  /** Serves the activity feed. Off by default, as the real node does not serve it yet and answers 404. */
  activity?: boolean
  /** Makes only the activity calls fail with this status. */
  activityFailsWith?: number
  /** The clock the feed is read against (the real one when none is given), so that a test fixes what `since` means. */
  activityClock?: () => number
}

const PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/activity$/

export const activityFeature: MockFeature<ActivityOptions, Pick<ActivityOptions, 'activity'>> = {
  // Not a capability of the node yet: it has none to say, and the route answers with its own words while the feed is off.
  select: (options) => (request, url, context) => {
    const matched = PATH.exec(url.pathname)
    if (matched === null || request.method !== 'GET') return undefined
    // The node looks the team up before it looks at the route: a team that is not there, or whose node has not been reached, is refused first.
    const view = context.teamView(matched[1] ?? '', matched[2] ?? '')
    if (view instanceof Response) return view
    if (options.activityFailsWith !== undefined) return failure(options.activityFailsWith, 'The activity could not be read.')
    if (options.activity !== true) return failure(404, 'The activity is not available.')
    const since = Date.parse(url.searchParams.get('since') ?? '')
    if (Number.isNaN(since)) return failure(400, 'since must be a time.')
    const limit = Math.min(MAX_EVENTS, Math.max(1, Number(url.searchParams.get('limit') ?? MAX_EVENTS)))
    // Agents of the org's other teams may write to this team's, and the other way round.
    const outsiders = [...context.views().values()].filter((other) => other.org === view.org && other.team !== view.team).flatMap((other) => other.people.filter((person) => person.kind === 'agent').map((person) => person.id))
    return json(activityFor(view, since, (options.activityClock ?? Date.now)(), limit, outsiders))
  },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (_query, resolved) => (resolved.activity ? { activity: true } : {}),
  toQuery: ({ activity }) => (activity === true ? [['activity', '1']] : []),
}
