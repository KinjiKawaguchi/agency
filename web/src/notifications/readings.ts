import type { ConversationAnswer, ConversationListAnswer } from '../api/conversationAnswers'
import type { DecisionLog, DeviceList } from '../api/clientApi'
import type { Team } from '../api/teams'
import type { TeamState } from '../api/queries'
import type { ConversationReading, Reading, TeamReading } from './engine'

/** What the engine reads of a team the node answered for. */
export const teamReadingOf = ({ view, mine, waitingOnViewer }: Team): TeamReading => ({
  org: view.org,
  team: view.team,
  ok: true,
  mine: [...mine],
  waitingOnViewer: [...waitingOnViewer],
  blocked: view.work.flatMap((item) => (item.blocked === undefined ? [] : [{ ref: item.ref, reason: item.blocked.reason }])),
})

/** A team the node could not answer for, or has not answered for yet: nothing is read of it. */
export const unreadTeam = (org: string, team: string): TeamReading => ({ org, team, ok: false, mine: [], waitingOnViewer: [], blocked: [] })

/** The teams of the account, each as read, failed, or still loading (which counts as not read). */
export function teamReadings(orgs: ReadonlyArray<{ org: { id: string }; teams: ReadonlyArray<{ ref: { id: string }; state: TeamState }> }>): TeamReading[] {
  return orgs.flatMap(({ org, teams }) => teams.map(({ ref, state }) => (state.status === 'ready' ? teamReadingOf(state.team) : unreadTeam(org.id, ref.id))))
}

/** The public keys of the devices that wait to be added. */
export const deviceKeysOf = (list: DeviceList | undefined): string[] | null => (list === undefined ? null : list.requests.map((request) => request.publicKey))

/** The decision log by id and state. */
export const decisionStatesOf = (log: DecisionLog | undefined): Reading['decisions'] => (log === undefined ? null : log.entries.map((entry) => ({ id: entry.id, state: entry.state.kind })))

/** A conversation with an agent, by the org, the team and the target the node names the agent by. */
export interface WantedConversation {
  org: string
  team: string
  talkWith: string
}

/** The conversation a page address names (`/talk/<org>/<team>/<talkWith>`), the one on screen; nothing for any other page. */
export function conversationOnScreen(pathname: string): WantedConversation | undefined {
  const found = /^\/talk\/([^/]+)\/([^/]+)\/([^/]+)$/.exec(pathname)
  if (found === null) return undefined
  try {
    // stand-in-ok(index): a group of a pattern that matched, which has all three
    return { org: decodeURIComponent(found[1] ?? ''), team: decodeURIComponent(found[2] ?? ''), talkWith: decodeURIComponent(found[3] ?? '') }
  } catch {
    return undefined
  }
}

const sameConversation = (a: WantedConversation, b: WantedConversation): boolean => a.org === b.org && a.team === b.team && a.talkWith === b.talkWith

/** The conversations a list says await a reply. */
const awaitingOf = (list: ConversationListAnswer | undefined): WantedConversation[] =>
  // stand-in-ok(optional): a list not read yet names no conversation
  (list?.agents ?? []).filter((agent) => agent.isAwaitingReply).map(({ org, team, talkWith }): WantedConversation => ({ org, team, talkWith }))

/**
 * The conversations the list named as awaiting a reply before and does not now. The node stops saying a conversation awaits as soon as the reply is
 * kept, which can be before the page has read that reply in the conversation: each of these is read once more, or that reply is never told.
 */
export function conversationsEnded(before: ConversationListAnswer | undefined, now: ConversationListAnswer | undefined): WantedConversation[] {
  const still = awaitingOf(now)
  return awaitingOf(before).filter((one) => !still.some((other) => sameConversation(one, other)))
}

/** The conversations to read for what is new: those awaiting a reply (the list says which), those that stopped awaiting and are read once more, and the one on screen, each once. */
export function conversationsToRead(list: ConversationListAnswer | undefined, onScreen: WantedConversation | undefined, ended: readonly WantedConversation[] = []): WantedConversation[] {
  return [...awaitingOf(list), ...ended, ...(onScreen === undefined ? [] : [onScreen])].filter((one, index, all) => all.findIndex((other) => sameConversation(one, other)) === index)
}

/** What the engine reads of a conversation: the ids of the replies in it, or that it could not be read (no answer yet). */
export const conversationReadingOf = (wanted: WantedConversation, answer: ConversationAnswer | undefined): ConversationReading => ({
  ...wanted,
  ok: answer !== undefined,
  // stand-in-ok(optional): a conversation not read has no replies, and `ok` says it was not read, so that nothing is made of it
  replies: (answer?.entries ?? []).flatMap((entry) => (entry.kind === 'reply' ? [entry.id] : [])),
})
