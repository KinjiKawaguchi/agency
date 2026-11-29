import conversationSample from '../../../testdata/conversation.client.sample.json' with { type: 'json' }
import listSample from '../../../testdata/conversation-list.sample.json' with { type: 'json' }
import { act, screen } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { CONVERSATIONS_KEY } from '../api/queries'
import { currentQueryClient, refreshQueries, renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

// An agent's reply, told in the page: the conversations that await a reply, and the one on screen, are read; the first read of each is its baseline.
const agent = (listSample.agents as Array<Record<string, unknown>>).find((one) => one.talkWith === 'swe-1')!
const conversation = (replies: string[]) => ({
  ...structuredClone(conversationSample),
  talkWith: 'swe-1',
  label: 'SWE 1',
  isAwaitingReply: replies.length === 0,
  entries: [
    { kind: 'message', id: 'm-1', at: '2026-11-29T12:00:00Z', text: 'Can you take the login ticket?', state: 'delivered' },
    ...replies.map((id) => ({ kind: 'reply', id, at: '2026-11-29T12:05:00Z', text: 'Yes, on it.', inReplyTo: ['m-1'] })),
  ],
})

/** A node whose answers a test changes: the options object is read at each request. */
function nodeWith(replies: string[]) {
  const answers = { list: { agents: [agent], unavailable: [] as unknown[] }, conversations: [conversation(replies)] as unknown[] }
  return { answers, node: createTestNode({ conversations: true, conversationAnswers: answers }) }
}

describe('an agent’s reply, said in the page', () => {
  it('tells the viewer an agent replied, by its label, once, and does not tell the text', async () => {
    const { answers, node } = nodeWith([])
    renderApp({ path: '/overview', node, enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Overview' })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(screen.queryByText(/replied/)).not.toBeInTheDocument()
    answers.conversations = [conversation(['c-0100'])]
    await refreshQueries(CONVERSATIONS_KEY)
    expect(await screen.findByText('AI agent “SWE 1” replied')).toBeInTheDocument()
    expect(screen.getAllByText('AI agent “SWE 1” replied')).toHaveLength(1)
    expect(screen.queryByText(/Yes, on it/)).not.toBeInTheDocument()
  })

  it('tells a reply the list learns of first: the node stops saying the conversation awaits as soon as the reply is kept', async () => {
    const { answers, node } = nodeWith([])
    const reads: string[] = []
    const client = createApiClient((request) => {
      const path = new URL(request.url, 'http://mock.local').pathname
      if (path.endsWith('/conversations/swe-1')) reads.push(path)
      return node.handle(request)
    })
    renderApp({ path: '/overview', node, client, enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Overview' })
    await new Promise((resolve) => setTimeout(resolve, 300))
    // The reply is kept and the list is read alone, and says nothing awaits: the conversation is read once more for it.
    answers.conversations = [conversation(['c-0100'])]
    answers.list = { agents: [{ ...agent, isAwaitingReply: false }], unavailable: [] }
    await act(async () => {
      await currentQueryClient().refetchQueries({ queryKey: CONVERSATIONS_KEY, exact: true })
    })
    expect(await screen.findByText('AI agent “SWE 1” replied')).toBeInTheDocument()
    // It was told once, and the conversation is let go after that read: it is not read on and on, and the reply is not told again.
    await new Promise((resolve) => setTimeout(resolve, 500))
    const readsWhenTold = reads.length
    await new Promise((resolve) => setTimeout(resolve, 3_500))
    expect(reads.length).toBe(readsWhenTold)
    expect(screen.getAllByText('AI agent “SWE 1” replied')).toHaveLength(1)
  })

  it('tells nothing of the replies that are there when the conversation is first read: they are its baseline', async () => {
    const { node } = nodeWith(['c-0100', 'c-0101'])
    // The list says it awaits a reply, so that it is read; the answer already holds two replies.
    renderApp({ path: '/overview', node, enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Overview' })
    await new Promise((resolve) => setTimeout(resolve, 400))
    expect(screen.queryByText(/replied/)).not.toBeInTheDocument()
  })

  it('does not tell a reply that arrives in the conversation on screen, where it is already drawn, in words', async () => {
    const { answers, node } = nodeWith([])
    renderApp({ path: '/talk/acme/app/swe-1', node, enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Conversation with SWE 1' })
    answers.conversations = [conversation(['c-0100'])]
    await refreshQueries(CONVERSATIONS_KEY)
    expect(await screen.findByText('Yes, on it.')).toBeInTheDocument()
    expect(screen.queryByText('AI agent “SWE 1” replied')).not.toBeInTheDocument()
  })

  it('reads nothing of conversations on a node that does not list `agentMessages`', async () => {
    const node = createTestNode()
    const requests: string[] = []
    const client = createApiClient((request) => {
      requests.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/overview', node, client, enrolled: true })
    await screen.findByRole('heading', { level: 1, name: 'Overview' })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(requests.length).toBeGreaterThan(3)
    expect(requests.filter((path) => path.includes('conversations'))).toEqual([])
    expect(screen.queryByText(/replied/)).not.toBeInTheDocument()
  })

  it('reads no conversation even when the address names one, on a node that does not take messages for agents', async () => {
    const node = createTestNode()
    const requests: string[] = []
    const client = createApiClient((request) => {
      requests.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/talk/acme/app/lead', node, client, enrolled: true })
    await new Promise((resolve) => setTimeout(resolve, 400))
    expect(requests.length).toBeGreaterThan(3)
    expect(requests.filter((path) => path.includes('conversations'))).toEqual([])
  })
})
