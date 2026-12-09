import { STILL_READING } from '../../api/stillReading.ts'
import { effortReport } from '../effort.ts'
import { evaluationReport } from '../evaluation.ts'
import { failure, json, type MockFeature } from './feature.ts'

/**
 * The evaluation of an org (`GET /api/orgs/{org}/evaluation`, the speed of its teams) and where its teams' tokens went by work type (`GET /api/orgs/{org}/effort`,
 * the capability `effort`). The two are one feature: the effort is the evaluation's cost, drawn over the same days, and a node that has the one has the other
 * unless it is made without.
 */
export interface EvaluationOptions {
  /** Serves the evaluation numbers. Off by default, as the real node does not serve them yet and answers 404. */
  evaluation?: boolean
  /** Makes only the evaluation calls fail with this status. */
  evaluationFailsWith?: number
  /** A team the evaluation routes leave out, naming it in `unavailable` with a reason, as the node does for a team that cannot answer. */
  evaluationUnavailableTeam?: string
  /** With `evaluationUnavailableTeam`: the number of answers that list it as still being read from GitHub, as a node does while it reads for the first time; it answers with the team after them. */
  evaluationStillReading?: number
  /** The team whose runtime reports no token usage: the evaluation gives it no cost (not 0). */
  evaluationNoUsageTeam?: string
  /** The evaluation answer carries each team's participants, as it does for the team's owner (left out for anyone else). */
  participants?: boolean
  /** A node with the evaluation also serves the effort and says so with the `effort` capability; `false` makes it a node without it: not listed, and the route answers 404. */
  effort?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/(evaluation|effort)$/

export const evaluationFeature: MockFeature<EvaluationOptions, Pick<EvaluationOptions, 'evaluation' | 'participants'>> = {
  // The evaluation is not a capability of the node yet; the effort is, and a node has it with the evaluation.
  capability: ({ evaluation, effort }) => (evaluation === true && effort !== false ? 'effort' : undefined),
  select: (options) => {
    // A node that is still reading a team says so for its first answers, and then answers with it: the count is the node's, not a request's.
    let reads = 0
    return (request, url, context) => {
      const matched = PATH.exec(url.pathname)
      if (matched === null || request.method !== 'GET') return undefined
      if (options.evaluationFailsWith !== undefined) return failure(options.evaluationFailsWith, 'The evaluation could not be read.')
      if (options.evaluation !== true) return failure(404, 'The evaluation is not available.')
      const org = matched[1] ?? ''
      const all = context.teamsOf(org)
      if (all === undefined) return failure(404, 'No such organization.')
      const days = Number(url.searchParams.get('days') ?? 14)
      if (!Number.isInteger(days) || days < 1 || days > 90) return failure(400, 'days must be between 1 and 90.')
      const route = matched[2]
      const stillReading = options.evaluationUnavailableTeam !== undefined && options.evaluationStillReading !== undefined && route === 'evaluation' && reads++ < options.evaluationStillReading
      const left = options.evaluationUnavailableTeam === undefined || (options.evaluationStillReading !== undefined && !stillReading) ? undefined : options.evaluationUnavailableTeam
      const teams = all.filter((team) => team !== left)
      if (route === 'effort' && options.effort === false) return failure(404, 'No such route.')
      const report = route === 'effort' ? effortReport(org, teams, days, context.now) : evaluationReport(org, teams, days, context.now, options.participants === true, options.evaluationNoUsageTeam === undefined ? [] : [options.evaluationNoUsageTeam])
      return json(left !== undefined && all.includes(left) ? { ...report, unavailable: [{ team: left, reason: stillReading ? STILL_READING : 'Its node did not answer.', ...(stillReading ? {} : { code: 'couldNotReach' }) }] } : report)
    }
  },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (_query, resolved) => ({ ...(resolved.evaluation ? { evaluation: true } : {}), ...(resolved.participants ? { participants: true } : {}) }),
  toQuery: ({ evaluation, participants }) => [...(evaluation === true ? [['evaluation', '1'] as [string, string]] : []), ...(participants === true ? [['participants', '1'] as [string, string]] : [])],
}
