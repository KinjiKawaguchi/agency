// The owner's conversations with agents come from the node and are read once, here, before a screen sees them (docs/protocol.md, "Conversations with
// agents"). The node has checked every text; a screen draws it beside other text, so it is made printable again. A word this client does not know (a state
// of a message or of an agent that a later release adds) is read as unknown and never fails the answer, and an entry of a kind it does not know is left out.
import type { PersonState } from './teamview'
import type { Custody } from '../../../bindings/Custody'
import type { MessageState } from '../../../bindings/MessageState'
import { MalformedAnswer } from './malformedAnswer'
import { isTalkTarget } from './talkTarget'
import { waitOf, type ShownWait } from './waitsOn'
import { printable, printableText } from '../shared/printable'

type Raw = Record<string, unknown>

export type ShownMessageState = MessageState | 'unknown'

export interface ShownAgent {
  org: string
  team: string
  teamLabel: string
  /** The target a message names, and the conversation's key in its route. */
  talkWith: string
  label: string
  /** Left out when the node does not say: never drawn as idle. */
  state?: PersonState
  orgAgent?: string
  /** `text` is the node's one-line last line; left out for a reply held back, and by a node from before it: never stood in for. */
  last?: { at: string; kind: LastKind; text?: string; state?: MessageState }
  isAwaitingReply: boolean
  /** How many of the agent's replies the account has not read, as the node counts them: left out when the node keeps no read marks, so it is never 0 by default and never counted by the client. */
  unread?: number
  /** In the answer of a search: the newest entry that holds the words searched for, with its line around the match. Left out for an agent that matched by its name or its team alone. */
  hit?: { id: string; at: string; kind: 'message' | 'reply'; text: string }
  /** The key custodies a device must have for the team's node to take its messages. Empty when the node names none: the team's setting is wrong and its agents take no messages. */
  takesCustody: readonly Custody[]
}

export interface ConversationListAnswer {
  /** Newest conversation first. */
  agents: readonly ShownAgent[]
  /** The teams the node could not read: a list with no agent says "no agent takes messages" only when this is empty. */
  unavailable: ReadonlyArray<{ org: string; team: string }>
}

export type ShownItem =
  /** `waitsOn`: only of a queued message, and left out when the node does not say. */
  | { kind: 'message'; id: string; at: string; text: string; state: ShownMessageState; reason?: string; code?: 'agentGone'; waitsOn?: ShownWait }
  /** `isWrittenAgain`: the agent wrote it after a held reply answered one of the owner's messages; left out when it did not. */
  | { kind: 'reply'; id: string; at: string; text: string; inReplyTo: readonly string[]; isWrittenAgain?: true }
  | { kind: 'held'; id: string; at: string; inReplyTo: readonly string[] }

export interface ConversationAnswer {
  org: string
  team: string
  teamLabel: string
  talkWith: string
  label: string
  state?: PersonState
  /** Left out until the home node has read the team's node: the screen then says it is being read, never "no messages". */
  readAt?: string
  /** Only the home node can count new replies and identify the first one. */
  unread?: number
  firstUnread?: string
  isAwaitingReply: boolean
  /** Oldest first. */
  entries: readonly ShownItem[]
}

const STATES: readonly PersonState[] = ['working', 'idle', 'away', 'unknown']
const MESSAGE_STATES: readonly MessageState[] = ['queued', 'delivered', 'expired', 'refused']
const LAST_KINDS = ['message', 'reply', 'held'] as const
/** An entry that holds the words searched for has words: a held reply, which has none, is never a hit. */
const HIT_KINDS = ['message', 'reply'] as const
/** A kind this client does not know is `unknown`: the entry is still there, so the row says when, never that nothing was written. */
type LastKind = (typeof LAST_KINDS)[number] | 'unknown'
const CUSTODIES: readonly Custody[] = ['hardware', 'browser', 'file']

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

/** The target of a conversation: one that does not fit its rule is not an answer to read (a list leaves such an agent out; a conversation refuses it). */
const target = (value: unknown, what: string): string => {
  if (!isTalkTarget(value)) throw new MalformedAnswer(what)
  return value
}

const flag = (value: unknown, what: string): boolean => {
  if (typeof value !== 'boolean') throw new MalformedAnswer(what)
  return value
}

/** A word of the node's that names a state, or nothing when it names none this client knows. */
const stateOf = (value: unknown): PersonState | undefined => STATES.find((one) => one === value)

/** The custodies a team takes, in the order of their rank; one this client does not know is left out, and a field left out is none. */
const custodiesOf = (value: unknown): readonly Custody[] => (value === undefined ? [] : CUSTODIES.filter((one) => asList(value, 'taken custodies').includes(one)))

/** A count the node gives of the replies not read: a whole number from 0; anything else is not a count and is left out (never 0 in its place). */
// Stryker disable next-line ConditionalExpression: Number.isInteger is false for anything that is not a number, so the typeof only narrows the type for the comparison; the same line with it taken out is no different to a caller.
const count = (value: unknown): number | undefined => (typeof value === 'number' && Number.isInteger(value) && value >= 0 ? value : undefined)

/** The hit of a search: the entry's id and time, its kind, and its line made printable. One that lacks a part is left out, as the agent then has only its own last line. */
function hitOf(value: unknown): ShownAgent['hit'] {
  if (typeof value !== 'object' || value === null) return undefined
  const given = value as Raw
  const kind = HIT_KINDS.find((one) => one === given.kind)
  if (typeof given.id !== 'string' || given.id === '' || typeof given.at !== 'string' || given.at === '' || kind === undefined || typeof given.text !== 'string') return undefined
  return { id: given.id, at: given.at, kind, text: printable(given.text) }
}

function lastOf(last: Raw): NonNullable<ShownAgent['last']> {
  const kind = LAST_KINDS.find((one) => one === last.kind) ?? 'unknown'
  const state = kind === 'message' ? MESSAGE_STATES.find((one) => one === last.state) : undefined
  return {
    at: text(last.at, 'last entry time'), kind,
    ...(last.text === undefined || kind === 'unknown' ? {} : { text: printable(text(last.text, 'last line')) }),
    ...(state === undefined ? {} : { state }),
  }
}

function agent(raw: unknown): ShownAgent {
  const given = asObject(raw, 'agent')
  const state = stateOf(given.state)
  const last = given.last === undefined ? undefined : asObject(given.last, 'last entry')
  return {
    org: text(given.org, 'agent org'),
    team: text(given.team, 'agent team'),
    teamLabel: printable(text(given.teamLabel, 'team label')),
    talkWith: target(given.talkWith, 'agent target'),
    label: printable(text(given.label, 'agent label')),
    ...(state === undefined ? {} : { state }),
    ...(given.orgAgent === undefined ? {} : { orgAgent: text(given.orgAgent, 'org agent') }),
    ...(last === undefined ? {} : { last: lastOf(last) }),
    isAwaitingReply: flag(given.isAwaitingReply, 'agent awaiting a reply'),
    ...(count(given.unread) === undefined ? {} : { unread: count(given.unread) as number }),
    ...(hitOf(given.hit) === undefined ? {} : { hit: hitOf(given.hit) as NonNullable<ShownAgent['hit']> }),
    // A custody of a later release is left out, as the node leaves it out; none named (the field is left out too) is none.
    takesCustody: custodiesOf(given.takesCustody),
  }
}

export function readConversationList(raw: unknown): ConversationListAnswer {
  const given = asObject(raw, 'answer')
  return {
    // An agent whose target does not fit the rule is left out, not shown: it could not be opened by a route that is safe to build.
    agents: asList(given.agents, 'agents').filter((one) => isTalkTarget((one as Raw | null)?.talkWith)).map(agent),
    unavailable: asList(given.unavailable, 'unavailable teams').map((one) => {
      const entry = asObject(one, 'unavailable team')
      return { org: text(entry.org, 'unavailable org'), team: text(entry.team, 'unavailable team') }
    }),
  }
}

const replyIds = (value: unknown): readonly string[] => asList(value, 'replied messages').map((id) => text(id, 'replied message'))

/** An entry as the screen draws it, or nothing for a kind this client does not know. */
function item(raw: unknown): ShownItem | undefined {
  const given = asObject(raw, 'entry')
  const id = text(given.id, 'entry id')
  const at = text(given.at, 'entry time')
  if (given.kind === 'message') {
    const reason = given.reason === undefined ? undefined : printable(text(given.reason, 'refusal'))
    const state = MESSAGE_STATES.find((one) => one === given.state) ?? 'unknown'
    const waitsOn = state === 'queued' ? waitOf(given.waitsOn) : undefined
    return {
      kind: 'message', id, at, text: printableText(text(given.text, 'message')), state,
      ...(reason === undefined ? {} : { reason }),
      ...(state === 'refused' && given.code === 'agentGone' ? { code: given.code } : {}),
      ...(waitsOn === undefined ? {} : { waitsOn }),
    }
  }
  // Only `true` says it; any other value is no say, and the thread is kept.
  if (given.kind === 'reply') return { kind: 'reply', id, at, text: printableText(text(given.text, 'reply')), inReplyTo: replyIds(given.inReplyTo), ...(given.isWrittenAgain === true ? { isWrittenAgain: true as const } : {}) }
  if (given.kind === 'held') return { kind: 'held', id, at, inReplyTo: replyIds(given.inReplyTo) }
  return undefined
}

export function readConversation(raw: unknown): ConversationAnswer {
  const given = asObject(raw, 'answer')
  const state = stateOf(given.state)
  const entries = asList(given.entries, 'entries').flatMap((one) => {
    const shown = item(one)
    return shown === undefined ? [] : [shown]
  })
  const unread = count(given.unread)
  const first = unread !== undefined && unread > 0 && typeof given.firstUnread === 'string'
    ? entries.find((entry) => entry.id === given.firstUnread && entry.kind !== 'message')
    : undefined
  return {
    org: text(given.org, 'org'),
    team: text(given.team, 'team'),
    teamLabel: printable(text(given.teamLabel, 'team label')),
    talkWith: target(given.talkWith, 'agent target'),
    label: printable(text(given.label, 'agent label')),
    ...(state === undefined ? {} : { state }),
    ...(given.readAt === undefined ? {} : { readAt: text(given.readAt, 'read time') }),
    isAwaitingReply: flag(given.isAwaitingReply, 'conversation awaiting a reply'),
    ...(unread === undefined ? {} : { unread }),
    ...(first === undefined ? {} : { firstUnread: first.id }),
    entries,
  }
}

/** The answer to a read mark: the conversation's unread replies. */
export function readUnread(raw: unknown): number {
  const unread = count(asObject(raw, 'answer').unread)
  if (unread === undefined) throw new MalformedAnswer('unread replies')
  return unread
}
