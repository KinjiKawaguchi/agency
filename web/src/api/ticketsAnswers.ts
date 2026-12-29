// The owner's tickets of an org come from the node and are read once, here, before a screen sees them (docs/protocol.md, "Tickets"). The node has
// checked each team's answer and made its text printable; the screen draws what is read here and works out no order of its own. A word the web does
// not know (a priority or a status a later release adds) is read as `unknown` and never fails the answer, and the text is made printable again, since
// a screen draws it beside other text.
import type { Priority, ReasonCode } from './clientApi'
import type { BlockedReason, WorkStatus } from './teamview'
import type { ChildCount as TicketCount } from '../../../bindings/ChildCount'
import type { Iteration as ShownIteration } from '../../../bindings/Iteration'
import type { Milestone as ShownMilestone } from '../../../bindings/Milestone'
import type { Tracker } from '../../../bindings/Tracker'
import { MalformedAnswer } from './malformedAnswer'
import { printable } from '../shared/printable'
import { peerText } from '../shared/peerText'
import { readReasonCode } from '../shared/reasonCode'

type Raw = Record<string, unknown>

export type ShownPriority = Priority | 'unknown'
export type ShownStatus = WorkStatus | 'unknown'
export type { ShownIteration, ShownMilestone, TicketCount, Tracker }

/** Why a ticket cannot go on, and since which day (`YYYY-MM-DD`). */
export interface ShownBlocked {
  reason: BlockedReason | 'unknown'
  since: string
}

export interface ShownPullRequest {
  repo: string
  number: number
  title: string
}

export interface ShownTicket {
  ref: string
  title: string
  status: ShownStatus
  team?: string
  assignee?: string
  points?: number
  priority?: ShownPriority
  effectivePriority?: ShownPriority
  prioritizeWith?: string
  /** The ref of the ticket right above it, which is its epic or another child of the same epic; none where the runtime does not say. */
  parent?: string
  blocked?: ShownBlocked
  /** The `id` of one of the team's `milestones`. */
  milestone?: string
  /** The `id` of one of the team's `iterations`. */
  iteration?: string
  pullRequests: readonly ShownPullRequest[]
}

export interface ShownEpic extends ShownTicket {
  children: readonly ShownTicket[]
  /** The place a `createTicket` names to make a ticket under this epic: given only where the runtime can make one, never worked out here. */
  createWith?: string
}

export interface TeamTickets {
  org: string
  team: string
  generatedAt: string
  /** The place a `createTicket` names to make a ticket in no epic (see `ShownEpic.createWith`). */
  createWith?: string
  epics: readonly ShownEpic[]
  withoutEpic: readonly ShownTicket[]
  /** The milestones its tickets name. An empty list says that they name none; without one the runtime does not say, which is not none. */
  milestones?: readonly ShownMilestone[]
  /** The iterations its tickets name, under the same rule. */
  iterations?: readonly ShownIteration[]
  /** The service the board is on; none for one this page does not know. */
  tracker?: Tracker
}

export interface OrgTicketsAnswer {
  org: string
  generatedAt: string
  teams: readonly TeamTickets[]
  /** `code` is the node's reason as a code, when it gave one (docs/protocol.md, "Reason codes"): a client that knows it says it in its own words. */
  unavailable: ReadonlyArray<{ team: string; reason: string; code?: ReasonCode }>
}

const PRIORITIES: readonly Priority[] = ['highest', 'high', 'medium', 'low', 'deferred']
const BLOCKED_REASONS: readonly BlockedReason[] = ['needsDecision', 'external', 'waitingOnPrevious', 'timeOrEquipment']
const TRACKERS: readonly Tracker[] = ['github', 'gitlab', 'linear', 'jira']
const STATUSES: readonly WorkStatus[] = ['backlog', 'next', 'inProgress', 'release', 'done']

const asObject = (value: unknown, what: string): Raw => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer(what)
  return value as Raw
}

const asList = (value: unknown, what: string): unknown[] => {
  if (!Array.isArray(value)) throw new MalformedAnswer(what)
  return value
}

const text = (value: unknown, what: string): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

/** A title: text the node always gives, which may be empty. */
const title = (value: unknown, what: string): string => {
  if (typeof value !== 'string') throw new MalformedAnswer(what)
  return printable(value)
}

const optionalText = (value: unknown, what: string): string | undefined => (value === undefined ? undefined : printable(text(value, what)))

const count = (value: unknown, what: string): number => {
  if (typeof value !== 'number' || !Number.isInteger(value) || value < 0) throw new MalformedAnswer(what)
  return value
}

const priorityOf = (value: unknown): ShownPriority | undefined =>
  value === undefined ? undefined : (PRIORITIES.find((one) => one === value) ?? 'unknown')

/** A calendar day, which a page works out days with. */
const day = (value: unknown, what: string): string => {
  const given = text(value, what)
  const time = Date.parse(`${given}T00:00:00Z`)
  if (Number.isNaN(time) || new Date(time).toISOString().slice(0, 10) !== given) throw new MalformedAnswer(what)
  return given
}

function blockedOf(raw: unknown): ShownBlocked {
  const given = asObject(raw, 'ticket block')
  return { reason: BLOCKED_REASONS.find((one) => one === given.reason) ?? 'unknown', since: day(given.since, 'day a ticket is blocked since') }
}

function countOf(raw: unknown): TicketCount {
  const given = asObject(raw, 'count of tickets')
  const total = count(given.total, 'count of tickets')
  const done = count(given.done, 'count of closed tickets')
  if (done > total) throw new MalformedAnswer('count of closed tickets')
  return { total, done }
}

function milestone(raw: unknown): ShownMilestone {
  const given = asObject(raw, 'milestone')
  return {
    id: text(given.id, 'milestone id'),
    title: title(given.title, 'milestone title'),
    ...(given.due === undefined ? {} : { due: day(given.due, 'milestone day') }),
    ...(given.tasks === undefined ? {} : { tasks: countOf(given.tasks) }),
  }
}

function iteration(raw: unknown): ShownIteration {
  const given = asObject(raw, 'iteration')
  const start = day(given.start, 'first day of an iteration')
  const end = day(given.end, 'last day of an iteration')
  if (end < start) throw new MalformedAnswer('last day of an iteration')
  return {
    id: text(given.id, 'iteration id'),
    title: title(given.title, 'iteration title'),
    start,
    end,
    ...(given.tasks === undefined ? {} : { tasks: countOf(given.tasks) }),
  }
}

function pullRequest(raw: unknown): ShownPullRequest {
  const given = asObject(raw, 'pull request')
  const number = count(given.number, 'pull request number')
  if (number === 0) throw new MalformedAnswer('pull request number')
  return { repo: text(given.repo, 'pull request repository'), number, title: title(given.title, 'pull request title') }
}

function ticket(raw: unknown): ShownTicket {
  const given = asObject(raw, 'ticket')
  const team = optionalText(given.team, 'ticket team')
  const assignee = optionalText(given.assignee, 'ticket holder')
  const points = given.points === undefined ? undefined : count(given.points, 'ticket points')
  const priority = priorityOf(given.priority)
  const effectivePriority = priorityOf(given.effectivePriority)
  const prioritizeWith = given.prioritizeWith === undefined ? undefined : text(given.prioritizeWith, 'priority target')
  return {
    ref: text(given.ref, 'ticket reference'),
    title: title(given.title, 'ticket title'),
    status: STATUSES.find((one) => one === given.status) ?? 'unknown',
    ...(team === undefined ? {} : { team }),
    ...(assignee === undefined ? {} : { assignee }),
    ...(points === undefined ? {} : { points }),
    ...(priority === undefined ? {} : { priority }),
    ...(effectivePriority === undefined ? {} : { effectivePriority }),
    ...(prioritizeWith === undefined ? {} : { prioritizeWith }),
    ...(given.parent === undefined ? {} : { parent: text(given.parent, 'ticket above') }),
    ...(given.blocked === undefined ? {} : { blocked: blockedOf(given.blocked) }),
    ...(given.milestone === undefined ? {} : { milestone: text(given.milestone, 'ticket milestone') }),
    ...(given.iteration === undefined ? {} : { iteration: text(given.iteration, 'ticket iteration') }),
    pullRequests: asList(given.pullRequests, 'pull requests').map(pullRequest),
  }
}

const placeOf = (value: unknown): string | undefined => (value === undefined ? undefined : text(value, 'place for a new ticket'))

function epic(raw: unknown): ShownEpic {
  const given = asObject(raw, 'epic')
  const createWith = placeOf(given.createWith)
  return { ...ticket(given), children: asList(given.children, 'children').map(ticket), ...(createWith === undefined ? {} : { createWith }) }
}

function team(raw: unknown): TeamTickets {
  const given = asObject(raw, 'team')
  const createWith = placeOf(given.createWith)
  const tracker = TRACKERS.find((one) => one === given.tracker)
  return {
    org: text(given.org, 'team org'),
    team: text(given.team, 'team'),
    generatedAt: text(given.generatedAt, 'team time'),
    ...(createWith === undefined ? {} : { createWith }),
    epics: asList(given.epics, 'epics').map(epic),
    withoutEpic: asList(given.withoutEpic, 'tickets in no epic').map(ticket),
    ...(given.milestones === undefined ? {} : { milestones: asList(given.milestones, 'milestones').map(milestone) }),
    ...(given.iterations === undefined ? {} : { iterations: asList(given.iterations, 'iterations').map(iteration) }),
    ...(tracker === undefined ? {} : { tracker }),
  }
}

export function readTickets(raw: unknown): OrgTicketsAnswer {
  const given = asObject(raw, 'answer')
  return {
    org: text(given.org, 'org'),
    generatedAt: text(given.generatedAt, 'time'),
    teams: asList(given.teams, 'teams').map(team),
    unavailable: asList(given.unavailable, 'unavailable teams').map((one) => {
      const entry = asObject(one, 'unavailable team')
      const code = readReasonCode(entry.code)
      return { team: text(entry.team, 'unavailable team'), reason: peerText(text(entry.reason, 'reason')), ...(code === undefined ? {} : { code }) }
    }),
  }
}
