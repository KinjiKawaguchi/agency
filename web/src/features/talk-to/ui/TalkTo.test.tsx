import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { TALK_ICON, iconId } from '@/icons/names'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

/** A list the node gives, with no team it could not read. */
const listOf = (agents: readonly object[]) => ({ agents, unavailable: [] })
const agent = (fields: { org?: string; team: string; talkWith: string; label: string; orgAgent?: string }) => ({ org: 'acme', teamLabel: fields.team, isAwaitingReply: false, ...fields })

beforeEach(() => window.localStorage.clear())

describe('"Talk to" on the org screen', () => {
  const chartNode = (list: object) => createTestNode({ chart: 'sample', conversations: true, conversationAnswers: { list } })
  const card = async (label: string): Promise<HTMLElement> => (await screen.findAllByText(label))[0]?.closest('[data-person]') as HTMLElement

  /** The icon button as the page draws it: no word on the screen, one speech bubble of the icon set, and the word with the agent's name as its name and its title. */
  const expectOnlyTheBubble = (link: HTMLElement, name: string): void => {
    expect(link).toHaveAttribute('title', name)
    expect(link.textContent).toBe('')
    expect(link.querySelectorAll('svg')).toHaveLength(1)
    expect(link.querySelector('svg use')).toHaveAttribute('href', `#${iconId(TALK_ICON)}`)
  }

  it('is on the row of an org agent the node lists, as the speech-bubble icon alone, and opens its conversation', async () => {
    renderApp({ path: '/org', node: chartNode(listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' })])), enrolled: true })
    const link = await within(await card('App lead')).findByRole('link', { name: 'Talk to App lead' })
    expect(link).toHaveAttribute('href', '/talk/acme/app/lead')
    expectOnlyTheBubble(link, 'Talk to App lead')
  })

  it('is the same icon button in the head of the agent’s page', async () => {
    renderApp({ path: '/org/acme/app?person=app-lead', node: chartNode(listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' })])), enrolled: true })
    // The head is looked up at each try: while the page's files come, its shape has a head of its own, without the button. The row in the tree has a button of the same name.
    const link = await waitFor(() => within(screen.getByRole('heading', { level: 2, name: /App lead/ }).closest('header') as HTMLElement).getByRole('link', { name: 'Talk to App lead' }))
    expectOnlyTheBubble(link, 'Talk to App lead')
  })

  it('is the same icon button on the line of a participant the team’s view gives a talkWith, in the state tab of a unit', async () => {
    const node = chartNode(listOf([agent({ team: 'app', talkWith: 'swe-1', label: 'Backend' })]))
    const client = createApiClient(async (request) => {
      const answer = await node.handle(request)
      if (new URL(request.url, 'http://mock.local').pathname !== '/api/orgs/acme/teams/app/view') return answer
      const body = (await answer.json()) as { view: { people: Array<Record<string, unknown>> } }
      const people = body.view.people.map((person) => (person.id === 'backend' ? { ...person, talkWith: 'swe-1' } : person))
      return new Response(JSON.stringify({ ...body, view: { ...body.view, people } }), { status: answer.status, headers: { 'content-type': 'application/json' } })
    })
    renderApp({ path: '/org/acme/app', node, client, enrolled: true })
    expectOnlyTheBubble(await screen.findByRole('link', { name: 'Talk to Backend' }), 'Talk to Backend')
  })

  it('is on no row the node does not list: another agent, a person, an agent of another org, and never as a disabled button', async () => {
    const list = listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' }), agent({ org: 'zed', team: 'ops', talkWith: 'dev', label: 'Dev', orgAgent: 'dev-lead' })])
    renderApp({ path: '/org', node: chartNode(list), enrolled: true })
    await within(await card('App lead')).findByRole('link', { name: 'Talk to App lead' })
    expect(within(await card('Development lead')).queryByRole('link', { name: /Talk to/ })).not.toBeInTheDocument()
    expect(within(await card('Carol')).queryByRole('link', { name: /Talk to/ })).not.toBeInTheDocument()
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
    expect(screen.queryByRole('link', { name: /Talk to/ })).not.toBeInTheDocument()
    expect(asked).not.toContain('/api/conversations')
  })

  it('says it in Japanese, by the glossary’s word', async () => {
    renderApp({ path: '/org', node: chartNode(listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' })])), enrolled: true, locale: 'ja' })
    const link = await within(await card('App lead')).findByRole('link', { name: 'App leadに話しかける' })
    expectOnlyTheBubble(link, 'App leadに話しかける')
  })
})
