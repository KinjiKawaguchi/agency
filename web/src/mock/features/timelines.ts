// The mock node's `GET /api/orgs/{org}/teams/{team}/timelines`: what each agent of a team plans and does. The team's agents take these in turn: one at work,
// one waiting for an answer, and one whose record cannot be read. The times are the node's clock's, and every word is made up.
import type { AgentTimeline, Step, StepState, Timelines } from '../../api/calls/timelines.ts'
import type { TeamView } from '../../api/teamview.ts'
import { json, type MockFeature } from './feature.ts'

export interface TimelinesOptions {
  /** A node that gives a team's timelines to its members and lists the `timelines` capability; otherwise the route answers 404. */
  timelines?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/timelines$/

const minutesBefore = (now: Date, minutes: number): string => new Date(now.getTime() - minutes * 60_000).toISOString().replace(/\.\d{3}Z$/, 'Z')

interface Told {
  state: StepState
  title?: string
  line?: string
  /** How many minutes ago it began and, once over, ended. */
  begun?: number
  ended?: number
}

/** The one time of a step that has begun: a done step was being done over it. */
function spansOf(now: Date, { state, begun, ended }: Told): Step['spans'] {
  if (begun === undefined) return []
  return [{ state: state === 'done' ? 'doing' : state, from: minutesBefore(now, begun), ...(ended === undefined ? {} : { to: minutesBefore(now, ended) }) }]
}

function stepOf(now: Date, id: string, told: Told): Step {
  const { state, title, line, begun, ended } = told
  return {
    id,
    ...(title === undefined ? {} : { title }),
    ...(line === undefined ? {} : { line }),
    state,
    isWithheld: title === undefined,
    changedAt: minutesBefore(now, ended ?? begun ?? 60),
    isUnchanged: false,
    spans: spansOf(now, told),
    steps: [],
  }
}

function builder(name: string, now: Date): AgentTimeline {
  const steps = [
    stepOf(now, 'b1', { state: 'done', title: 'Read the receiver', line: 'Ids were not kept', begun: 57, ended: 49 }),
    stepOf(now, 'b2', { state: 'done', begun: 49, ended: 37 }),
    stepOf(now, 'b3', { state: 'doing', title: 'Prevent a race on concurrent delivery', line: 'Writing the retry', begun: 37 }),
    stepOf(now, 'b4', { state: 'todo', title: 'Write the resend test' }),
    stepOf(now, 'b5', { state: 'todo', title: 'Ask for a review' }),
  ]
  const runs = [{ id: 'run1', text: 'Run the receiver tests', step: 'b3', from: minutesBefore(now, 12) }]
  return { name, steps, runs, requests: [], isUnreadable: false }
}

function reviewer(name: string, now: Date, view: TeamView): AgentTimeline {
  const steps = [
    stepOf(now, 'r1', { state: 'done', title: 'Read the migration steps', begun: 60, ended: 52 }),
    stepOf(now, 'r2', { state: 'waiting', title: 'Try the steps in staging', line: 'Waiting for write access', begun: 30 }),
    stepOf(now, 'r3', { state: 'todo', title: 'Send the findings' }),
  ]
  const requests = view.requests.filter((request) => request.from === name).map((request) => ({ id: request.id, step: 'r2' }))
  return { name, steps, runs: [], requests, isUnreadable: false }
}

const unreadable = (name: string): AgentTimeline => ({ name, steps: [], runs: [], requests: [], isUnreadable: true })

const AGENTS = [builder, reviewer, unreadable] as const

/** The answer for a team at the node's time `now`. */
export function timelinesAt(view: TeamView, now: Date): Timelines {
  const agents = view.people.filter((person) => person.kind === 'agent').map((person, index) => (AGENTS[index % AGENTS.length] ?? unreadable)(person.id, now, view))
  return { org: view.org, team: view.team, generatedAt: minutesBefore(now, 0), since: minutesBefore(now, 24 * 60), agents }
}

/** Which agent of the org each agent of a team's view is, as the home node says it in the view's `agentParties`: in the sample org, the team's id and the name. */
export const agentPartiesOf = (view: TeamView): { name: string; id: string }[] => view.people.filter((person) => person.kind === 'agent').map((person) => ({ name: person.id, id: `${view.team}-${person.id}` }))

export const timelinesFeature: MockFeature<TimelinesOptions, TimelinesOptions> = {
  capability: 'timelines',
  select: (options) =>
    options.timelines !== true
      ? undefined
      : (request, url, context) => {
          const matched = PATH.exec(url.pathname)
          if (matched === null || request.method !== 'GET') return undefined
          const view = context.teamView(matched[1] ?? '', matched[2] ?? '')
          return view instanceof Response ? view : json(timelinesAt(view, context.now))
        },
  isOwnerRoute: (pathname) => PATH.test(pathname),
  fromQuery: (query) => (query?.get('timelines') === '1' ? { timelines: true } : {}),
  /** Whether the node gives the team's timelines. */
  toQuery: ({ timelines }) => (timelines === true ? [['timelines', '1']] : []),
}
