import { usageReport } from '../fixtures.ts'
import { failure, json, type MockFeature } from './feature.ts'

/** The tokens a team used (`GET /api/orgs/{org}/teams/{team}/usage`, the costs screen): made-up figures over the days asked. */
export interface UsageOptions {
  /** Serves token use. Off by default, as the real node does not serve it yet and answers 404. */
  usage?: boolean
  /** Makes only the token use calls fail with this status. */
  usageFailsWith?: number
}

const PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/usage$/

export const usageFeature: MockFeature<UsageOptions, Pick<UsageOptions, 'usage'>> = {
  // Not a capability of the node yet: it has none to say, and the route answers with its own words while it is off.
  select: (options) => (request, url, context) => {
    const matched = PATH.exec(url.pathname)
    if (matched === null || request.method !== 'GET') return undefined
    // The node looks the team up before it looks at the route: a team that is not there, or whose node has not been reached, is refused first.
    const view = context.teamView(matched[1] ?? '', matched[2] ?? '')
    if (view instanceof Response) return view
    if (options.usageFailsWith !== undefined) return failure(options.usageFailsWith, 'Token usage could not be read.')
    if (options.usage !== true) return failure(404, 'Token usage is not available.')
    const days = Number(url.searchParams.get('days') ?? 14)
    return Number.isInteger(days) && days >= 1 && days <= 90 ? json(usageReport(view, days, context.now)) : failure(400, 'days must be between 1 and 90.')
  },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (_query, resolved) => (resolved.usage ? { usage: true } : {}),
  toQuery: ({ usage }) => (usage === true ? [['usage', '1']] : []),
}
