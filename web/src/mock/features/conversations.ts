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
  /** The node lists `conversationSearch` and answers `POST /api/conversations/search` (the owner's alone). */
  conversationSearch?: boolean
  /** The node lists `conversationUnread`: it counts the replies not read (`unread` in the list), and moves the read mark of a conversation on `POST .../read`. */
  conversationUnread?: boolean
  /** The replies not read at the start, by the agent's target; an agent not named here has none. Needs `conversationUnread`. */
  unreadCounts?: Readonly<Record<string, number>>
}

// A writable team for the mock browser. Tests of restricted teams supply their own list.
const writable = { ...list, agents: list.agents.map((agent) => ({ ...agent, takesCustody: ['hardware', 'browser', 'file'] })) }

const LIST_PATH = '/api/conversations'
const SEND_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/messages$/
const ONE_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/conversations\/([^/]+)$/
const SEARCH_PATH = '/api/conversations/search'
const READ_PATH = /^\/api\/orgs\/([^/]+)\/teams\/([^/]+)\/conversations\/([^/]+)\/read$/

interface Held { org: string; team: string; talkWith: string; label?: string; teamLabel?: string; entries?: Array<{ id: string; at: string; kind: string; text?: string }> }

/** The line of an entry around the words searched for: its first line with them, as the node gives it (cut at 160 characters). */
const lineOf = (text: string, query: string): string => {
  const line = text.split(/\r?\n/).find((one) => one.toLowerCase().includes(query.toLowerCase())) ?? text
  const folded = line.replace(/\s+/g, ' ').trim()
  return folded.length <= 160 ? folded : `${folded.slice(0, 159)}…`
}

export const conversationsFeature: MockFeature<ConversationsOptions, Pick<ConversationsOptions, 'conversations' | 'conversationSearch' | 'conversationUnread' | 'unreadCounts'>> = {
  capability: 'agentMessages',
  select: (options, context) => {
    if (options.conversations !== true) return undefined
    const known = (): Held[] => [...(options.conversationAnswers?.conversations ?? [conversation])] as Held[]
    // What the node keeps of the read marks: the replies not read, for each agent, which a mark moves forward only.
    const unread = new Map<string, number>(Object.entries(options.unreadCounts ?? {}))
    const listed = (): unknown => {
      const given = (options.conversationAnswers?.list ?? writable) as { agents: Array<Record<string, unknown>> }
      return options.conversationUnread === true ? { ...given, agents: given.agents.map((one) => ({ ...one, unread: unread.get(String(one.talkWith)) ?? 0 })) } : given
    }
    return async (request, url) => {
      if (request.method === 'POST' && url.pathname === SEARCH_PATH && options.conversationSearch === true) {
        const body = await context.readWrite(request)
        if (body instanceof Response) return body
        const q = typeof (body.body as { q?: unknown } | null)?.q === 'string' ? ((body.body as { q: string }).q) : ''
        if (q.trim() === '' || [...q].length > 100) return failure(400, 'The words to look for are 1 to 100 characters.')
        const given = listed() as { agents: Array<Record<string, unknown>>; unavailable: unknown }
        const agents = given.agents.flatMap((one) => {
          const held = known().find((conversation) => conversation.org === one.org && conversation.team === one.team && conversation.talkWith === one.talkWith)
          const entries = [...(held?.entries ?? [])].reverse().filter((entry) => typeof entry.text === 'string' && entry.text.toLowerCase().includes(q.toLowerCase()))
          const named = [one.label, one.teamLabel].some((word) => typeof word === 'string' && word.toLowerCase().includes(q.toLowerCase()))
          const newest = entries[0]
          if (newest === undefined) return named ? [one] : []
          return [{ ...one, hit: { id: newest.id, at: newest.at, kind: newest.kind === 'message' ? 'message' : 'reply', text: lineOf(newest.text ?? '', q) } }]
        })
        return json({ ...given, agents })
      }
      if (request.method === 'POST' && options.conversationUnread === true) {
        const marked = READ_PATH.exec(url.pathname)
        if (marked !== null) {
          const [, org, team, talkWith] = marked.map((part) => decodeURIComponent(part ?? ''))
          const body = await context.readWrite(request)
          if (body instanceof Response) return body
          const through = (body.body as { through?: unknown } | null)?.through
          const found = known().find((one) => one.org === org && one.team === team && one.talkWith === talkWith)
          const entries = found?.entries ?? []
          const at = entries.findIndex((entry) => entry.id === through)
          if (found === undefined || at < 0) return failure(404, 'No such entry.')
          const after = entries.slice(at + 1).filter((entry) => entry.kind === 'reply' || entry.kind === 'held').length
          unread.set(talkWith ?? '', Math.min(unread.get(talkWith ?? '') ?? 0, after))
          return json({ unread: unread.get(talkWith ?? '') })
        }
      }
      if (request.method !== 'GET') return undefined
      if (url.pathname === LIST_PATH) return json(listed())
      const matched = ONE_PATH.exec(url.pathname)
      if (matched === null) return undefined
      const [, org, team, talkWith] = matched.map((part) => decodeURIComponent(part ?? ''))
      const found = known().find((one) => one.org === org && one.team === team && one.talkWith === talkWith)
      if (found === undefined) return failure(404, 'No such conversation.')
      const sent = (options.sentMessages?.() ?? []).filter((one) => one.body.org === org && one.body.team === team && one.body.to === talkWith)
      const own = sent.map((one) => ({ kind: 'message', id: one.body.id, at: one.body.at, text: one.body.text, state: options.messageOutcome ?? 'queued' }))
      return json({ ...found, entries: [...(found.entries ?? []), ...own] })
    }
  },
  isOwnerRoute: (pathname) => pathname === LIST_PATH || pathname === SEARCH_PATH || ONE_PATH.test(pathname) || READ_PATH.test(pathname) || SEND_PATH.test(pathname),
  fromQuery: (query) => ({
    ...(query?.get('conversations') === '1' ? { conversations: true } : {}),
    ...(query?.get('conversationSearch') === '1' ? { conversationSearch: true } : {}),
    ...(query?.get('conversationUnread') === '1' ? { conversationUnread: true } : {}),
    ...(query?.get('unreadCounts') === null || query?.get('unreadCounts') === undefined ? {} : { unreadCounts: Object.fromEntries((query.get('unreadCounts') ?? '').split(',').flatMap((pair) => { const [key, value] = pair.split(':'); return key === undefined || value === undefined || Number.isNaN(Number(value)) ? [] : [[key, Number(value)] as const] })) }),
  }),
  toQuery: ({ conversations, conversationSearch, conversationUnread, unreadCounts }) => [
    ...(conversations === true ? [['conversations', '1'] as [string, string]] : []),
    ...(conversationSearch === true ? [['conversationSearch', '1'] as [string, string]] : []),
    ...(conversationUnread === true ? [['conversationUnread', '1'] as [string, string]] : []),
    ...(unreadCounts === undefined ? [] : [['unreadCounts', Object.entries(unreadCounts).map(([key, value]) => `${key}:${value}`).join(',')] as [string, string]]),
  ],
}
