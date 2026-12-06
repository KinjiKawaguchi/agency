import { ApiError } from '../errors'
import type { ConversationListAnswer } from '../conversationAnswers'
import { at } from '../routes'
import { isTalkTarget } from '../talkTarget'
import { checked, type Transport } from './transport'

export interface TalkCalls {
  /**
   * The agents whose name, team or kept entries hold `q` (1 to 100 characters, not only white space), as the list is, each with the newest entry that does (`hit`). The words are
   * in the body and never in a URL. The owner's alone (403 for anyone else); only a node that lists `conversationSearch` has it.
   */
  searchConversations: (q: string) => Promise<ConversationListAnswer>
  /** Moves the account's read mark of a conversation to `through`, the newest entry that has been on the screen, and answers the replies still unread. The owner's alone (403), and 404 for an entry the conversation does not hold. */
  markConversationRead: (org: string, team: string, talkWith: string, through: string) => Promise<number>
}

// The calls only the Talk page makes: they are fetched with the page (`api.calls(talkCalls)`), not with the script every page loads.
export const talkCalls = ({ post }: Transport): TalkCalls => ({
  searchConversations: async (q) => {
    const raw = await post<unknown>(at('POST /api/conversations/search'), { q })
    return checked((await import('../conversationAnswers')).readConversationList)(raw)
  },
  markConversationRead: async (org, team, talkWith, through) => {
    if (!isTalkTarget(talkWith)) throw new ApiError('No such conversation.', 404)
    const raw = await post<unknown>(at('POST /api/orgs/{org}/teams/{team}/conversations/{target}/read', { org, team, target: talkWith }), { through })
    return checked((await import('../conversationAnswers')).readUnread)(raw)
  },
})
