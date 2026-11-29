import conversation from '../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import list from '../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import type { Message, Signed } from '../../api/clientApi'
import { failure, json, type MockFeature } from './feature.ts'

/** The owner's conversations with agents (`GET /api/conversations` and one conversation): what the node answers in its own test. */
export interface ConversationsOptions {
  /** A node that serves conversations to its owner and lists the `agentMessages` capability; otherwise the routes answer 404. */
  conversations?: boolean
  /** The answers to give instead of the node's samples, for a test of a state the samples do not hold (the list and each conversation, as the node would write them). */
  conversationAnswers?: { list?: unknown; conversations?: readonly unknown[] }
  /** What the node has taken from the owner (given by the mock node, not by a test): added to a conversation as the messages it holds, in the state `messageOutcome` says. */
  sentMessages?: () => readonly Signed<Message>[]
  messageOutcome?: 'queued' | 'delivered'
}

const LIST_PATH = '/api/conversations'
const SEND_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/messages$/
const ONE_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/conversations\/([^/]+)$/

export const conversationsFeature: MockFeature<ConversationsOptions, Pick<ConversationsOptions, 'conversations'>> = {
  capability: 'agentMessages',
  select: (options) =>
    options.conversations !== true
      ? undefined
      : (request, url) => {
          if (request.method !== 'GET') return undefined
          if (url.pathname === LIST_PATH) return json(options.conversationAnswers?.list ?? list)
          const matched = ONE_PATH.exec(url.pathname)
          if (matched === null) return undefined
          const [, org, team, talkWith] = matched.map((part) => decodeURIComponent(part ?? ''))
          const known = [...(options.conversationAnswers?.conversations ?? [conversation])] as Array<{ org: string; team: string; talkWith: string }>
          const found = known.find((one) => one.org === org && one.team === team && one.talkWith === talkWith)
          if (found === undefined) return failure(404, 'No such conversation.')
          const sent = (options.sentMessages?.() ?? []).filter((one) => one.body.org === org && one.body.team === team && one.body.to === talkWith)
          const own = sent.map((one) => ({ kind: 'message', id: one.body.id, at: one.body.at, text: one.body.text, state: options.messageOutcome ?? 'queued' }))
          return json({ ...found, entries: [...((found as { entries?: unknown[] }).entries ?? []), ...own] })
        },
  isOwnerRoute: (pathname) => pathname === LIST_PATH || ONE_PATH.test(pathname) || SEND_PATH.test(pathname),
  fromQuery: (query) => (query?.get('conversations') === '1' ? { conversations: true } : {}),
  toQuery: ({ conversations }) => (conversations === true ? [['conversations', '1']] : []),
}
