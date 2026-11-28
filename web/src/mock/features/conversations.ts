import conversation from '../../../../testdata/conversation.client.sample.json' with { type: 'json' }
import list from '../../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { failure, json, type MockFeature } from './feature.ts'

/** The owner's conversations with agents (`GET /api/conversations` and one conversation): what the node answers in its own test. */
export interface ConversationsOptions {
  /** A node that serves conversations to its owner and lists the `agentMessages` capability; otherwise the routes answer 404. */
  conversations?: boolean
  /** The answers to give instead of the node's samples, for a test of a state the samples do not hold (the list and each conversation, as the node would write them). */
  conversationAnswers?: { list?: unknown; conversations?: readonly unknown[] }
}

const LIST_PATH = '/api/conversations'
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
          return found === undefined ? failure(404, 'No such conversation.') : json(found)
        },
  isOwnerRoute: (pathname) => pathname === LIST_PATH || ONE_PATH.test(pathname),
  fromQuery: (query) => (query?.get('conversations') === '1' ? { conversations: true } : {}),
  toQuery: ({ conversations }) => (conversations === true ? [['conversations', '1']] : []),
}
