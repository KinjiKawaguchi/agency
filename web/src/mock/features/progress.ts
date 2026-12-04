import { fundingOf, progressReport } from '../progress.ts'
import { failure, json, type MockFeature } from './feature.ts'

/** How the org is doing in one read (`GET /api/orgs/{org}/progress`, the capability `orgProgress`), for the owner: the evaluation's numbers added up, the members' time, and the funding (also on its own: `GET /api/funding`). */
export interface ProgressOptions {
  /** A node that answers the org's progress (it lists `orgProgress`); otherwise the route answers 404. */
  progress?: boolean
  /** Makes the progress call fail with this status. */
  progressFailsWith?: number
  /** A team the answer leaves out, naming it in `unavailable`, as the node does for a team that cannot answer. */
  progressUnavailableTeam?: string
}

const PATH = /^\/api\/orgs\/([^/]+)\/progress$/
const FUNDING = '/api/funding'

export const progressFeature: MockFeature<ProgressOptions, { progressUnavailable?: string }> = {
  capability: ({ progress }) => (progress === true ? 'orgProgress' : undefined),
  select: (options) => {
    if (options.progress !== true) return undefined
    return (request, url, context) => {
      if (request.method !== 'GET') return undefined
      if (url.pathname === FUNDING) return options.progressFailsWith === undefined ? json(fundingOf(context.now)) : failure(options.progressFailsWith, 'The funding could not be read.')
      const matched = PATH.exec(url.pathname)
      if (matched === null) return undefined
      if (options.progressFailsWith !== undefined) return failure(options.progressFailsWith, 'The progress could not be read.')
      const org = matched[1] ?? ''
      const teams = context.teamsOf(org)
      if (teams === undefined) return failure(404, 'No such organization.')
      const days = Number(url.searchParams.get('days') ?? 7)
      if (!Number.isInteger(days) || days < 1 || days > 90) return failure(400, 'days must be between 1 and 90.')
      return json(progressReport(org, teams, days, context.now, options.progressUnavailableTeam))
    }
  },
  isOwnerRoute: (pathname) => PATH.test(pathname) || pathname === FUNDING,
  // The progress is the node's answer behind the evaluation screens, so it is on with the evaluation.
  fromQuery: (query, { evaluation }) => {
    const left = query?.get('progressUnavailable') ?? undefined
    return evaluation ? { progress: true, ...(left === undefined ? {} : { progressUnavailableTeam: left }) } : {}
  },
  /** The team the answer leaves out (`progressUnavailable=<team>`). */
  toQuery: ({ progressUnavailable }) => (progressUnavailable === undefined ? [] : [['progressUnavailable', progressUnavailable]]),
}
