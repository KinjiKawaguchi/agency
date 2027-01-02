import type { ConversationAnswer } from '@/api/conversationAnswers'
import type { DecisionLog, DeviceList } from '@/api/clientApi'
import type { Team } from '@/api/teams'
import type { Messages } from '@/i18n/en'
import type { NoticeEvent } from './engine'
import { isOutcomeUnknown } from '@/shared/refusalCode'
import '@/i18n/areas/notices'

export interface Lookups {
  teams: readonly Team[]
  devices: DeviceList | undefined
  decisions: DecisionLog | undefined
  /** The conversations the client reads: the label and the target of the agent a reply came from are found here. */
  conversations?: readonly ConversationAnswer[]
}

/**
 * Where a notice leads: the page that shows what it is about (for one request, that request on the desk; for blocked work, the page of the team's unit, at the tab it
 * opens on, the unit of the same id; for one participant who waits, their own page where the org's chart has `member`, and else their conversation).
 */
export type NoticeTarget = { to: '/desk'; item?: string } | { to: '/org'; org: string; unit: string } | { to: '/devices' } | { to: '/talk'; conversation?: { org: string; team: string; talkWith: string }; member?: { org: string; id: string } }

export interface Notice {
  message: string
  /** The same with no title, label, team, or reason in it (a count is none): what may leave the page when the node hides titles. */
  plain: string
  tone: 'info' | 'error'
  target: NoticeTarget
  /**
   * Names what a notice is about, so that a browser replaces one notification with another about the same thing
   * (the page's and a worker's, for one event): `request/<org>/<team>/<id>`, `device`, `decision/<id>`. Only a
   * notice of one event, of a kind a worker is also told of, has one.
   */
  tag?: string
}

/** The most notices one reading shows; the rest are counted in the last. */
const MOST = 3

/** `org/team/rest` of a key, split at the first two slashes: what follows is an id or a ref and may hold any character. */
function placeOf(rest: string): { org: string; team: string; item: string } {
  const first = rest.indexOf('/')
  const second = rest.indexOf('/', first + 1)
  return { org: rest.slice(0, first), team: rest.slice(first + 1, second), item: rest.slice(second + 1) }
}

const teamOf = (lookups: Lookups, org: string, team: string): Team | undefined => lookups.teams.find((one) => one.view.org === org && one.view.team === team)

const keysOf = (events: readonly NoticeEvent[], kind: NoticeEvent['kind'], prefix: string): string[] => events.filter((event) => event.kind === kind).map((event) => event.key.slice(prefix.length))

/** The page of one participant who waits: the member of the chart the node says they are, and the conversation with them where their team gives one. */
function waitingTargetOf(owner: Team | undefined, org: string, team: string, participant: string): NoticeTarget {
  const member = owner?.agentParties.get(participant) ?? owner?.personParties.get(participant)
  const talkWith = owner?.view.people.find((one) => one.id === participant)?.talkWith
  return { to: '/talk', ...(talkWith === undefined ? {} : { conversation: { org, team, talkWith } }), ...(member === undefined ? {} : { member: { org, id: member } }) }
}

/** Whether the log says of a refused decision that nobody can know if it took effect: it is then not told as refused. */
function mayHaveTakenEffect(lookups: Lookups, id: string): boolean {
  const state = lookups.decisions?.entries.find((one) => one.id === id)?.state
  return state?.kind === 'refused' && isOutcomeUnknown(state.code)
}

/**
 * What to tell the viewer about some events, in their words, in the page only: one notice for each kind (and for
 * each state of a decision), the first of a kind named, the others counted. A refused decision is an error. The
 * devices screen lists devices by itself, so it asks for none.
 */
export function noticesFor(events: readonly NoticeEvent[], lookups: Lookups, t: Messages, { onDevices, onConversation }: { onDevices: boolean; onConversation?: { org: string; team: string; talkWith: string } | undefined }): Notice[] {
  const text = t.notices
  const found: Notice[] = []

  const requests = keysOf(events, 'request', 'request:')
  if (requests.length > 0) {
    const { org, team, item } = placeOf(requests[0] ?? '' /* stand-in-ok(index): the first of a list that is not empty */)
    const owner = teamOf(lookups, org, team)
    const title = owner?.view.requests.find((one) => one.id === item)?.title
    const target: NoticeTarget = requests.length === 1 ? { to: '/desk', item: `${org}:${team}:${item}` } : { to: '/desk' }
    found.push({ tone: 'info', target, ...(requests.length === 1 ? { tag: `request/${org}/${team}/${item}` } : {}), message: text.request(requests.length, title ?? item, owner?.view.label ?? team), plain: requests.length === 1 ? text.hidden.request : text.request(requests.length, '', '') })
  }

  const participants = keysOf(events, 'participant', 'participant:')
  if (participants.length > 0) {
    const { org, team, item } = placeOf(participants[0] ?? '' /* stand-in-ok(index): the first of a list that is not empty */)
    const owner = teamOf(lookups, org, team)
    const label = owner?.view.people.find((one) => one.id === item)?.label
    // Several who wait have no page of their own: the conversations show each of them.
    const target: NoticeTarget = participants.length === 1 ? waitingTargetOf(owner, org, team, item) : { to: '/talk' }
    found.push({ tone: 'info', target, message: text.participant(participants.length, label ?? item), plain: participants.length === 1 ? text.hidden.participant : text.participant(participants.length, '') })
  }

  const blocked = keysOf(events, 'blocked', 'blocked:')
  if (blocked.length > 0) {
    const { org, team, item } = placeOf(blocked[0] ?? '' /* stand-in-ok(index): the first of a list that is not empty */)
    const owner = teamOf(lookups, org, team)
    const work = owner?.view.work.find((one) => one.ref === item)
    found.push({ tone: 'info', target: { to: '/org', org, unit: team }, message: text.blocked(blocked.length, work?.title ?? item, owner?.view.label ?? team, work?.blocked === undefined ? undefined : text.blockedReasons[work.blocked.reason]), plain: blocked.length === 1 ? text.hidden.blocked : text.blocked(blocked.length, '', '', undefined) })
  }

  const devices = onDevices ? [] : keysOf(events, 'device', 'device:')
  if (devices.length > 0) {
    const label = lookups.devices?.requests.find((one) => one.publicKey === devices[0])?.label
    found.push({ tone: 'info', target: { to: '/devices' }, ...(devices.length === 1 ? { tag: 'device' } : {}), message: text.device(devices.length, label ?? text.aDevice), plain: devices.length === 1 ? text.hidden.device : text.device(devices.length, '') })
  }

  // A reply in the conversation that is open is already on the screen: it is not told again. Any other is told by the agent's label, and a tap opens
  // its conversation. The reply's text is never in a notice.
  const replies = keysOf(events, 'reply', 'reply:').flatMap((key) => {
    const { org, team, item } = placeOf(key)
    const conversation = lookups.conversations?.find((one) => one.org === org && one.team === team && one.entries.some((entry) => entry.kind === 'reply' && entry.id === item))
    const isOnScreen = onConversation !== undefined && conversation !== undefined && onConversation.org === org && onConversation.team === team && onConversation.talkWith === conversation.talkWith
    return isOnScreen ? [] : [{ org, team, item, conversation }]
  })
  // Told by the agents that replied, not by the replies: one agent that replied twice is one agent. A reply whose conversation is not known stands for itself.
  const agents = new Map(replies.map(({ org, team, item, conversation }) => [conversation === undefined ? `${org}/${team}/${item}` : `${conversation.org}/${conversation.team}/${conversation.talkWith}`, conversation]))
  if (agents.size > 0) {
    const one = agents.size === 1 ? [...agents.values()][0] : undefined
    const place = one === undefined ? undefined : { org: one.org, team: one.team, talkWith: one.talkWith }
    found.push({ tone: 'info', target: place === undefined ? { to: '/talk' } : { to: '/talk', conversation: place }, ...(place === undefined ? {} : { tag: `reply/${place.org}/${place.team}/${place.talkWith}` }), message: text.reply(agents.size, one?.label ?? '' /* stand-in-ok(optional): the label is named only for one agent of a conversation that was read; for any other the message names none */), plain: text.hidden.reply })
  }

  const decided = events.filter((event) => event.kind === 'decision').map((event) => ({ id: event.key.slice('decision:'.length, event.key.lastIndexOf(':')), state: event.key.slice(event.key.lastIndexOf(':') + 1) })).map((one) => ({ ...one, state: one.state === 'refused' && mayHaveTakenEffect(lookups, one.id) ? 'unknown' : one.state }))
  for (const state of ['unknown', 'refused', 'queued', 'applied', 'delivered']) {
    const some = decided.filter((one) => one.state === state)
    if (some.length === 0) continue
    const entry = lookups.decisions?.entries.find((one) => one.id === some[0]?.id)
    const reason = state === 'refused' && entry?.state.kind === 'refused' ? entry.state.message : undefined
    // The card of a decision that may have taken effect has the reason and the way to decide again.
    const target: NoticeTarget = state === 'unknown' && some.length === 1 ? { to: '/desk', item: `decided:${some[0]?.id}` } : { to: '/desk' }
    const single = some.length === 1 ? { refused: text.hidden.decisionRefused, unknown: text.hidden.decisionUnknown }[state] : undefined
    found.push({ tone: state === 'refused' || state === 'unknown' ? 'error' : 'info', target, ...(some.length === 1 ? { tag: `decision/${some[0]?.id}` } : {}), message: text.decision(state, some.length, entry?.title ?? '' /* stand-in-ok(optional): a decision logged without a title has none to name, in a notice of something that has just happened */, reason), plain: single ?? text.decision(state, some.length, '', undefined) })
  }

  return found.length <= MOST ? found : [...found.slice(0, MOST - 1), { tone: 'info', target: { to: '/desk' }, message: text.more(found.length - (MOST - 1)), plain: text.more(found.length - (MOST - 1)) }]
}
