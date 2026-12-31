import { movedTo } from '@/api/moves'
import { requestKey, type Team } from '@/api/teams'
import type { RequestHold, RequestInTalk } from '@/api/clientApi'
import type { PersonStatus, RequestKind, TeamRequest, TeamView } from '@/api/teamview'
import { compareNewestFirst } from '@/i18n/instant'
import { personOf, presenceOf } from '@/entities/person/@x/request'
import type { FailedAnswer } from './failedAnswer'

export type GroupId = RequestKind | 'others'

/** Display order of the groups in the inbox: the decisions the viewer is asked for (a proposal, or a pending decision), the questions, then what waits for others. */
export const GROUP_ORDER: readonly GroupId[] = ['proposal', 'pendingDecision', 'question', 'others']

/** Where a group stands in the order the inbox lists them: a proposal and a pending decision are the same kind of item, a decision. */
const rankOf = (group: GroupId): number => (group === 'proposal' || group === 'pendingDecision' ? 0 : GROUP_ORDER.indexOf(group))

/** When the last post of a request was made: the last message of its thread, or the request itself. */
export const lastAtOf = (request: TeamRequest): string => request.thread?.at(-1)?.at ?? request.createdAt

export interface DeskItem {
  /** Unique across orgs and teams. Also the key of the item's draft. */
  key: string
  group: GroupId
  request: TeamRequest
  view: TeamView
  /** Absent when the request comes from something that is not a person on the team, such as the board. */
  drafter: PersonStatus | undefined
  /** The person it is addressed to: the viewer when it is theirs, otherwise whoever `to` names. */
  decider: PersonStatus | undefined
  /** True when the node lists the request as the viewer's to decide. */
  isMine: boolean
  /** Whom the request is for, when it is addressed to a seat or an external party that the viewer answers for; the label, as the owner wrote it. */
  relayedFor: string | undefined
  /** The viewer put it off: until when, if a time was set. */
  held?: RequestHold
  /** The viewer is in talk about it: whether a reply came that they have not seen. */
  inTalk?: RequestInTalk
  hasChanged?: boolean
  canPutOff?: boolean
}

/** The member can read the thread on the team's turn. Answering waits for the member's turn. */
export const canDecide = (item: DeskItem): boolean => item.isMine && item.request.waiting !== 'team'

/** The node's mine list alone belongs in the count, the menu and the order of requests to answer. */
export const isWaiting = (item: DeskItem): boolean => item.isMine && item.held === undefined && item.inTalk === undefined

/** What waits in the inbox: the viewer's open requests, changes to sign, and stopped answers. */
export function waitingForViewer<Request, Signature, Failure extends FailedAnswer>(requests: readonly Request[], signatures: readonly Signature[], failures: readonly Failure[], itemOf: (request: Request) => DeskItem, backed?: ReadonlyMap<string, FailedAnswer>): Array<Request | Signature | Failure> {
  const waiting = requests.filter((request) => {
    const item = itemOf(request)
    return isWaiting(item) || backed?.has(item.key) === true
  })
  return [...waiting, ...signatures, ...failures]
}

export const itemKey = (view: TeamView, request: TeamRequest): string => requestKey(view, request)

function toItem(team: Team, request: TeamRequest): DeskItem {
  const { view, viewer, mine, relayedFor, changed, hasGroups } = team
  const read = { held: team.held?.get(request.id), inTalk: team.inTalk?.get(request.id) }
  // Whose it is is the node's call, because it knows how runtime names map to people; the desk only reads it.
  const isMine = mine.has(request.id) || read.held !== undefined || read.inTalk !== undefined
  // The viewer's own move only changes the group of a request that is theirs.
  const { held: hold, inTalk: talk } = movedTo(team, request) ?? read
  const waits = isMine && hold === undefined && talk === undefined
  const to = isMine ? viewer : request.to // shown-ok(lookup): the name whose person is looked for, never drawn as it is
  return {
    key: itemKey(view, request),
    group: isMine ? request.kind : 'others',
    request,
    view,
    drafter: personOf(view, request.from), // shown-ok(lookup): the name whose person is looked for
    decider: to === undefined ? undefined : personOf(view, to),
    isMine,
    // The viewer has seen the change by putting it off or commenting on it: the node drops the mark then too.
    ...(waits && changed?.has(request.id) ? { hasChanged: true } : {}),
    ...(hasGroups && waits ? { canPutOff: true } : {}),
    relayedFor: relayedFor.get(request.id),
    ...(hold === undefined ? {} : { held: hold }),
    ...(talk === undefined ? {} : { inTalk: talk }),
  }
}

/** The people (not work refs) that are stopped until the request is decided. */
export const blockedPeople = (item: DeskItem): PersonStatus[] =>
  item.request.blocks.flatMap((name) => {
    const person = personOf(item.view, name)
    return person === undefined ? [] : [person]
  })

function compareItems(a: DeskItem, b: DeskItem): number {
  return rankOf(a.group) - rankOf(b.group) || compareNewestFirst(lastAtOf(a.request), lastAtOf(b.request))
}

/** Requests from every team, grouped as the inbox lists them, the newest post first within a group. */
export function openItems(teams: readonly Team[]): DeskItem[] {
  return teams.flatMap((team) => team.view.requests.map((request) => toItem(team, request))).toSorted(compareItems)
}

/** The requests the viewer has to decide, across every team. */
export const countWaitingOnOwner = (teams: readonly Team[]): number => openItems(teams).filter(isWaiting).length

/** The same count for each team of one org that has any, in the teams' order: which teams of the org the viewer's answers are wanted in. */
export const waitingPerTeam = (teams: readonly Team[], org: string): Array<{ team: Team; count: number }> =>
  teams.flatMap((team) => {
    const count = team.view.org === org ? countWaitingOnOwner([team]) : 0
    return count === 0 ? [] : [{ team, count }]
  })

export interface Situation {
  waitingOnYou: number
  working: number
  total: number
  mine: number
}

/** The numbers behind the one-line summary. The viewer is not counted among the people. */
export function situationOf(teams: readonly Team[], items: readonly DeskItem[]): Situation {
  const others = teams.flatMap((team) => team.view.people.filter((person) => person.id !== team.viewer).map((person) => ({ person, waitingOnViewer: team.waitingOnViewer })))
  return {
    waitingOnYou: others.filter(({ person, waitingOnViewer }) => presenceOf(person, waitingOnViewer) === 'needs-you').length,
    working: others.filter(({ person }) => person.state === 'working').length,
    total: others.length,
    mine: items.filter(isWaiting).length,
  }
}

/**
 * The key `step` places away from `from` among `keys` (the order the list shows them in), stopping at the ends. With nothing of the order open
 * (no request, or one in a folded group or left out by the search), either step opens the first key.
 */
export function stepKey(keys: readonly string[], from: string | undefined, step: 1 | -1): string | undefined {
  const index = from === undefined ? -1 : keys.indexOf(from)
  if (index === -1) return keys[0]
  return keys[Math.max(0, Math.min(keys.length - 1, index + step))]
}

/** The key `step` places away from `from`, stopping at the ends. */
export function stepSelection(items: readonly DeskItem[], from: string | undefined, step: 1 | -1): string | undefined {
  if (items.length === 0) return undefined
  const index = items.findIndex((item) => item.key === from)
  const next = Math.max(0, Math.min(items.length - 1, (index === -1 ? 0 : index) + step))
  return items[next]?.key
}
