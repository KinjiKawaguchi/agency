import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

/** A list the node gives, with no team it could not read. */
const listOf = (agents: readonly object[]) => ({ agents, unavailable: [] })
const agent = (fields: { org?: string; team: string; talkWith: string; label: string; orgAgent?: string }) => ({ org: 'acme', teamLabel: fields.team, isAwaitingReply: false, ...fields })

beforeEach(() => window.localStorage.clear())

describe('"Talk to" on the org screen', () => {
  const chartNode = (list: object) => createTestNode({ chart: 'sample', conversations: true, conversationAnswers: { list } })
  const card = async (label: string): Promise<HTMLElement> => (await screen.findAllByText(label))[0]?.closest('[data-person]') as HTMLElement

  it('is on the row of an org agent the node lists, and opens its conversation', async () => {
    renderApp({ path: '/org', node: chartNode(listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' })])), enrolled: true })
    const link = await within(await card('App lead')).findByRole('link', { name: 'Talk to App lead' })
    expect(link).toHaveAttribute('href', '/talk/acme/app/lead')
    expect(link).toHaveTextContent('Talk to')
  })

  it('is on no row the node does not list: another agent, a person, an agent of another org, and never as a disabled button', async () => {
    const list = listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' }), agent({ org: 'zed', team: 'ops', talkWith: 'dev', label: 'Dev', orgAgent: 'dev-lead' })])
    renderApp({ path: '/org', node: chartNode(list), enrolled: true })
    await within(await card('App lead')).findByRole('link', { name: 'Talk to App lead' })
    expect(within(await card('Development lead')).queryByText('Talk to')).not.toBeInTheDocument()
    expect(within(await card('Carol')).queryByText('Talk to')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Talk to/ })).not.toBeInTheDocument()
  })

  it('is on no row toward a node that does not offer conversations, which is not asked for the list', async () => {
    const node = createTestNode({ chart: 'sample' })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    await card('App lead')
    expect(screen.queryByText('Talk to')).not.toBeInTheDocument()
    expect(asked).not.toContain('/api/conversations')
  })

  it('says it in Japanese, by the glossary’s word', async () => {
    renderApp({ path: '/org', node: chartNode(listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' })])), enrolled: true, locale: 'ja' })
    const link = await within(await card('App lead')).findByRole('link', { name: 'App leadに話しかける' })
    await waitFor(() => expect(link).toHaveTextContent('話しかける'))
  })
})
