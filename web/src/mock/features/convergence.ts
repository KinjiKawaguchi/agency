// The mock node's `GET /api/orgs/{org}/convergence`: what the home node says of each node of an org, the owner's alone. The sample has a node of every kind
// the screen draws: the home node up to date, a node late by more than 10 minutes, one that could not be reached and one whose release does not say, and a
// team in each state (running with a version applied, running with none said, not started, not configured). The times are the node's clock's.
import type { OrgConvergence } from '../../api/clientApi.ts'
import { failure, json, type MockFeature } from './feature.ts'

export interface ConvergenceOptions {
  /** A node that serves its owner the versions each node of an org holds and lists the `convergence` capability; otherwise the route answers 404. */
  convergence?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/convergence$/

const minutesBefore = (now: Date, minutes: number): string => new Date(now.getTime() - minutes * 60_000).toISOString().replace(/\.\d{3}Z$/, 'Z')

/** The answer for an org at the node's time `now`: version 5 is the newest, held for 40 minutes, and the second node still holds 4. */
export function convergenceAt(org: string, now: Date): OrgConvergence {
  const since = minutesBefore(now, 40)
  return {
    org,
    newest: { version: 5, since },
    nodes: [
      {
        node: { origin: 'https://alice.example', label: 'Alice’s node' },
        isHome: true,
        state: 'read',
        version: 5,
        tookAt: since,
        isLate: false,
        teams: [
          { team: 'app', state: 'running', applied: 5 },
          { team: 'lab', state: 'notConfigured' },
        ],
      },
      {
        node: { origin: 'https://carol.example', label: 'Carol’s node' },
        isHome: false,
        state: 'read',
        version: 4,
        tookAt: minutesBefore(now, 180),
        isLate: true,
        behindSince: since,
        teams: [
          { team: 'site', state: 'running' },
          { team: 'shop', state: 'notStarted' },
        ],
      },
      { node: { origin: 'https://dave.example', label: 'Dave’s node' }, isHome: false, state: 'unreachable', reason: 'This node could not get an answer from the node.', code: 'couldNotReach' },
      { node: { origin: 'https://erin.example', label: 'Erin’s node' }, isHome: false, state: 'notOffered', release: '0.15.0' },
    ],
  }
}

export const convergenceFeature: MockFeature<ConvergenceOptions, ConvergenceOptions> = {
  capability: 'convergence',
  select: (options) =>
    options.convergence !== true
      ? undefined
      : (request, url, context) => {
          const matched = PATH.exec(url.pathname)
          if (matched === null || request.method !== 'GET') return undefined
          const org = matched[1] ?? ''
          return context.teamsOf(org) === undefined ? failure(404, 'No such organization.') : json(convergenceAt(org, context.now))
        },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => (query?.get('convergence') === '1' ? { convergence: true } : {}),
  /** Whether the node serves the versions each node holds. */
  toQuery: ({ convergence }) => (convergence === true ? [['convergence', '1']] : []),
}
