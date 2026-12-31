import { screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages())

const pathOf = (request: Request): string => new URL(request.url, 'http://mock.local').pathname
const json = (body: unknown, status = 200): Response => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

/** The agents of the app team that the sample's view names (backend waits on the viewer, frontend on the lead, lead on nobody, docs is away), as the home node joins them to the org's agents. */
const AGENTS = [{ id: 'app-backend', label: 'Backend', name: 'backend' }, { id: 'app-frontend', label: 'Frontend', name: 'frontend' }, { id: 'app-lead', label: 'Lead', name: 'lead' }, { id: 'app-docs', label: 'Docs', name: 'docs' }]

function open(member: string, locale: 'en' | 'ja' = 'en', { extraRequest = false }: { extraRequest?: boolean } = {}) {
  const node = createTestNode({ chart: 'sample', activity: true, conversations: true, tickets: true })
  const client = createApiClient(async (request) => {
    const path = pathOf(request)
    const answer = await node.handle(request)
    if (path === '/api/orgs/acme/chart') {
      const chart = (await answer.json()) as { members: Array<{ id: string }> }
      const added = AGENTS.filter(({ id }) => !chart.members.some((one) => one.id === id)).map(({ id, label }) => ({ id, label, kind: 'agent', unit: 'app', heads: [] }))
      return json({ ...chart, members: [...chart.members, ...added] })
    }
    if (path === '/api/orgs/acme/teams/app/view') {
      const snapshot = (await answer.json()) as { view: { requests: Array<Record<string, unknown>> } }
      const more = extraRequest ? [{ ...snapshot.view.requests[0], id: 'r-extra', title: 'A second question', blocks: ['backend'] }] : []
      return json({ ...snapshot, view: { ...snapshot.view, requests: [...snapshot.view.requests, ...more] }, agentParties: AGENTS.map(({ id, name }) => ({ name, id })) })
    }
    return answer
  })
  return renderApp({ path: `/org/acme/app?person=${member}`, locale, node, client, enrolled: true, retryDelays: [0] })
}
const head = (): HTMLElement => document.querySelector('.unit-head') as HTMLElement
const kindLine = (): string => head().querySelector('.person-state')?.textContent ?? ''
/** The card over the page, of the request that waits for the viewer's answer. */
const card = (): HTMLElement | null => document.querySelector('.who-card-asks')

describe('what a member needs of the viewer, on their page', () => {
  it('says "Needs your answer" for a member the team says waits for the viewer, whatever the session is doing, with the request that holds them', async () => {
    open('app-backend')
    await screen.findByRole('heading', { level: 2, name: /Backend/ })
    await waitFor(() => expect(kindLine()).toBe('Agent · Needs your answer'))
    // The mark on the face says what they are doing, as in the tree and on a card; the words and the card say that an answer is waited for.
    await waitFor(() => expect(within(head()).getByRole('img', { name: 'Working' })).toBeInTheDocument())
    await waitFor(() => expect(card()?.textContent).toContain('Which database should the app use in production?'))
    expect(within(card() as HTMLElement).getByRole('link', { name: 'Reply' })).toHaveAttribute('href', expect.stringContaining('/org/acme/app?person=app-backend&request='))
    expect(card()?.textContent).not.toMatch(/more/)
  })

  it('says "Waiting" for a member who waits on someone else, and no request, since nothing waits on the viewer', async () => {
    open('app-frontend')
    await waitFor(() => expect(kindLine()).toBe('Agent · Waiting'))
    expect(card()).toBeNull()
  })

  it('says the state as before for a member who waits on nobody', async () => {
    open('app-lead')
    await waitFor(() => expect(head().textContent).toMatch(/Agent · Working since \d{1,2}:\d{2}/))
    expect(card()).toBeNull()
  })

  it('names the first request and how many more when several hold the member up', async () => {
    open('app-backend', 'en', { extraRequest: true })
    await waitFor(() => expect(card()?.textContent).toMatch(/\+1 more/))
    expect(card()?.textContent).toContain('Which database should the app use in production')
  })

  it('says it in Japanese', async () => {
    open('app-backend', 'ja')
    await waitFor(() => expect(head().textContent).toMatch(/あなたの返信待ち/))
    await waitFor(() => expect(card()).not.toBeNull())
    expect(within(card() as HTMLElement).getByRole('link', { name: '返信する' })).toBeInTheDocument()
  })
})
