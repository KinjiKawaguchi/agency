import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../api/client'
import { renderApp } from '../../test/render'
import { createTestNode } from '../../test/testDevice'

const isView = (request: Request): boolean => new URL(request.url, 'http://mock.local').pathname === '/api/orgs/acme/teams/app/view'

/** The node, with `agentParties` put in the answer of the app team's view as the home node would give it. */
function nodeWith(parties: readonly object[]) {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true })
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (!isView(request)) return answer
    return new Response(JSON.stringify({ ...(await answer.json()), agentParties: parties }), { status: answer.status, headers: { 'content-type': 'application/json' } })
  })
  return { node, client }
}
const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, ...nodeWith([{ name: 'lead', id: 'app-lead' }]), enrolled: true })

describe('the page of a person or an agent', () => {
  it('opens from the name in the tree, with the member’s name, kind and the state their team gives', async () => {
    const user = userEvent.setup()
    const { history } = open('/units/app')
    await user.click(await screen.findByRole('button', { name: 'App lead' }))
    await waitFor(() => expect(history.location.search).toContain('person=app-lead'))
    expect(await screen.findByRole('heading', { level: 2, name: /App lead/ })).toBeInTheDocument()
    const head = document.querySelector('.person-head') as HTMLElement
    await waitFor(() => expect(head.textContent).toMatch(/Agent · Working/))
  })

  it('goes back to the unit it was opened from', async () => {
    const user = userEvent.setup()
    const { history } = open('/units/app?person=app-lead')
    await user.click(await screen.findByRole('link', { name: '‹ App' }))
    await waitFor(() => expect(history.location.search).not.toContain('person='))
    expect(history.location.pathname).toBe('/units/app')
    expect(await screen.findByRole('heading', { level: 2, name: 'App' })).toBeInTheDocument()
  })

  it('tells the recent activity of the agent by its runtime name, newest first, and none of another’s', async () => {
    open('/units/app?person=app-lead')
    await screen.findByText('Recent activity')
    await waitFor(() => expect(document.querySelectorAll('.person-now .us-row').length).toBeGreaterThan(0))
    const rows = [...document.querySelectorAll('.person-now .us-row')]
    expect(rows.length).toBeLessThanOrEqual(8)
    const times = rows.map((row) => row.querySelector('time')?.getAttribute('datetime') ?? '')
    expect([...times].sort().reverse()).toEqual(times)
    expect(rows.every((row) => /lead/.test(row.textContent ?? '') || /A-|[A-Z]+-\d+/.test(row.textContent ?? ''))).toBe(true)
  })

  it('says where the member is, with the head marked, and links to the unit', async () => {
    open('/units/app?person=app-lead')
    const where = await screen.findByText('Where they are')
    const section = where.closest('section') as HTMLElement
    expect(within(section).getByRole('link', { name: 'App' })).toHaveAttribute('href', expect.stringContaining('/units/app'))
    expect(section.textContent).toContain('Head')
  })

  it('says a state it cannot read for an agent the node gives no participant for, and a person’s state is shown only when the runtime gives it', async () => {
    open('/units/dev?person=dev-lead')
    expect(await screen.findByText('Its state cannot be read')).toBeInTheDocument()
    open('/units/product?person=alice')
    expect(await screen.findByText('A person’s state is shown only when the team’s runtime gives it.')).toBeInTheDocument()
  })

  it('says there is no such member for a name the org does not have', async () => {
    open('/units/app?person=nobody')
    expect(await screen.findByText('No such member')).toBeInTheDocument()
  })

  it('says it in Japanese, with the owner’s words', async () => {
    open('/units/app?person=app-lead', 'ja')
    expect(await screen.findByText('いまやっていること')).toBeInTheDocument()
    expect(screen.getByText('最近の動き')).toBeInTheDocument()
    expect(screen.getByText('所属')).toBeInTheDocument()
    expect(screen.getByText('ライブ')).toBeInTheDocument()
  })
})
