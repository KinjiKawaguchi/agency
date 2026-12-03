import type { MessageResult } from '../../../../bindings/MessageResult'
import type { SignedMessageInput } from '../../../../bindings/SignedMessageInput'
import { ApiError } from '../errors'
import type { ConversationAnswer, ConversationListAnswer } from '../conversationAnswers'
import { at } from '../routes'
import { isTalkTarget } from '../talkTarget'
import { checked, type Transport } from './transport'

export type { Message } from '../../../../bindings/Message'
export type { MessageOutcome } from '../../../../bindings/MessageOutcome'
export type { MessageResult } from '../../../../bindings/MessageResult'
export type { SignedMessageInput } from '../../../../bindings/SignedMessageInput'

export interface ConversationsCalls {
  /** Sends a message to an agent, signed by one of the account's devices: kept by the node (202 `queued`) and carried on; the same signed message again is safe (202 `queued`, or 200 `delivered` once the team took it). A refusal is an error. */
  sendMessage: (org: string, team: string, input: SignedMessageInput) => Promise<MessageResult>
  /** The agents the account may talk to, newest conversation first, and the teams the node could not read. The team's owner's alone (403 for anyone else). */
  conversations: () => Promise<ConversationListAnswer>
  /** One conversation with an agent, `talkWith` being the target the list gave, oldest entry first. The team's owner's alone (403 for anyone else, 404 for an agent the team does not offer). */
  conversation: (org: string, team: string, talkWith: string) => Promise<ConversationAnswer>
  /**
   * The agents whose name, team or kept entries hold `q` (1 to 100 characters, not only white space), as the list is, each with the newest entry that does (`hit`). The words are
   * in the body and never in a URL. The owner's alone (403 for anyone else); only a node that lists `conversationSearch` has it.
   */
  searchConversations: (q: string) => Promise<ConversationListAnswer>
  /** Moves the account's read mark of a conversation to `through`, the newest entry that has been on the screen, and answers the replies still unread. The owner's alone (403), and 404 for an entry the conversation does not hold. */
  markConversationRead: (org: string, team: string, talkWith: string, through: string) => Promise<number>
}

// The readers of conversations are fetched with the Talk page's code, not with the script every page loads: nothing reads an answer before the page is asked for.
export const conversationsCalls = ({ get, post }: Transport): ConversationsCalls => ({
  sendMessage: (org, team, input) => post<MessageResult>(at('POST /api/orgs/{org}/teams/{team}/messages', { org, team }), input),
  conversations: async () => {
    const raw = await get<unknown>(at('GET /api/conversations'))
    return checked((await import('../conversationAnswers')).readConversationList)(raw)
  },
  searchConversations: async (q) => {
    const raw = await post<unknown>(at('POST /api/conversations/search'), { q })
    return checked((await import('../conversationAnswers')).readConversationList)(raw)
  },
  markConversationRead: async (org, team, talkWith, through) => {
    if (!isTalkTarget(talkWith)) throw new ApiError('No such conversation.', 404)
    const raw = await post<unknown>(at('POST /api/orgs/{org}/teams/{team}/conversations/{target}/read', { org, team, target: talkWith }), { through })
    return checked((await import('../conversationAnswers')).readUnread)(raw)
  },
  conversation: async (org, team, talkWith) => {
    // A target a path could resolve (`..`) is never made into a request: the node has no such conversation.
    if (!isTalkTarget(talkWith)) throw new ApiError('No such conversation.', 404)
    const raw = await get<unknown>(at('GET /api/orgs/{org}/teams/{team}/conversations/{target}', { org, team, target: talkWith }))
    return checked((await import('../conversationAnswers')).readConversation)(raw)
  },
})
