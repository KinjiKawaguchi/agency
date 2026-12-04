// The owner's conversations with agents come from the node and are read once, here, before a screen sees them (docs/protocol.md, "Conversations with
// agents"). The node has checked every text; a screen draws it beside other text, so it is made printable again. A word this client does not know (a state
// of a message or of an agent that a later release adds) is read as unknown and never fails the answer, and an entry of a kind it does not know is left out.
import type { PersonState } from './teamview'
import type { Custody } from '../../../bindings/Custody'
import type { MessageState } from '../../../bindings/MessageState'
import { MalformedAnswer } from './malformedAnswer'
import { isTalkTarget } from './talkTarget'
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
  last?: { at: string; kind: LastKind; text?: string }
  isAwaitingReply: boolean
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
  | { kind: 'message'; id: string; at: string; text: string; state: ShownMessageState; reason?: string }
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
  isAwaitingReply: boolean
  /** Oldest first. */
  entries: readonly ShownItem[]
}

const STATES: readonly PersonState[] = ['working', 'idle', 'away', 'unknown']
const MESSAGE_STATES: readonly MessageState[] = ['queued', 'delivered', 'expired', 'refused']
const LAST_KINDS = ['message', 'reply', 'held'] as const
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

function agent(raw: unknown): ShownAgent {
  const given = asObject(raw, 'agent')
  const state = stateOf(given.state)
  const last = given.last === undefined ? undefined : asObject(given.last, 'last entry')
  const lastKind: LastKind = LAST_KINDS.find((one) => one === last?.kind) ?? 'unknown'
  return {
    org: text(given.org, 'agent org'),
    team: text(given.team, 'agent team'),
    teamLabel: printable(text(given.teamLabel, 'team label')),
    talkWith: target(given.talkWith, 'agent target'),
    label: printable(text(given.label, 'agent label')),
    ...(state === undefined ? {} : { state }),
    ...(given.orgAgent === undefined ? {} : { orgAgent: text(given.orgAgent, 'org agent') }),
    ...(last === undefined ? {} : { last: { at: text(last.at, 'last entry time'), kind: lastKind, ...(last.text === undefined || lastKind === 'unknown' ? {} : { text: printable(text(last.text, 'last line')) }) } }),
    isAwaitingReply: flag(given.isAwaitingReply, 'agent awaiting a reply'),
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
    return { kind: 'message', id, at, text: printableText(text(given.text, 'message')), state: MESSAGE_STATES.find((one) => one === given.state) ?? 'unknown', ...(reason === undefined ? {} : { reason }) }
  }
  // Only `true` says it; any other value is no say, and the thread is kept.
  if (given.kind === 'reply') return { kind: 'reply', id, at, text: printableText(text(given.text, 'reply')), inReplyTo: replyIds(given.inReplyTo), ...(given.isWrittenAgain === true ? { isWrittenAgain: true as const } : {}) }
  if (given.kind === 'held') return { kind: 'held', id, at, inReplyTo: replyIds(given.inReplyTo) }
  return undefined
}

export function readConversation(raw: unknown): ConversationAnswer {
  const given = asObject(raw, 'answer')
  const state = stateOf(given.state)
  return {
    org: text(given.org, 'org'),
    team: text(given.team, 'team'),
    teamLabel: printable(text(given.teamLabel, 'team label')),
    talkWith: target(given.talkWith, 'agent target'),
    label: printable(text(given.label, 'agent label')),
    ...(state === undefined ? {} : { state }),
    ...(given.readAt === undefined ? {} : { readAt: text(given.readAt, 'read time') }),
    isAwaitingReply: flag(given.isAwaitingReply, 'conversation awaiting a reply'),
    entries: asList(given.entries, 'entries').flatMap((one) => {
      const shown = item(one)
      return shown === undefined ? [] : [shown]
    }),
  }
}
