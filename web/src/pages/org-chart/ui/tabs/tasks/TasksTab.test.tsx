import sample from '../../../../../../../testdata/client/tickets.json' with { type: 'json' }
import { render, screen, waitFor } from '@testing-library/react'
import type { OrgChart } from '@/api/clientApi'
import { createApiClient } from '@/api/client'
import { TabProviders } from './TabProviders'
import { createMockNode } from '@/mock/node'
import TasksTab from './TasksTab'
import { loadTaskParts } from './parts'

beforeAll(() => loadTaskParts())

const chart: OrgChart = {
  org: 'acme',
  label: 'Acme',
  version: 1,
  shape: 2,
  members: [],
  units: [
    { id: 'top', label: 'Top', holds: { people: 0, agents: 0 } },
    { id: 'app', label: 'App', parent: 'top', team: { node: 'https://alice.example' }, holds: { people: 0, agents: 0 } },
  ],
}
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

const isTickets = (request: Request): boolean => new URL(request.url).pathname.endsWith('/tickets')

/** The tab on a node that lists the capability (or not, or hosts the viewer as a guest), answering the tickets read with `answer`; `asked` counts the reads. */
function tab(answer: (request: Request) => Response | Promise<Response>, locale: 'en' | 'ja' = 'en', options: Parameters<typeof createMockNode>[0] = { tickets: true, moreOrgs: false }, org = 'acme') {
  window.localStorage.clear()
  const node = createMockNode(options)
  const asked: Request[] = []
  const client = createApiClient(async (request) => {
    if (!isTickets(request)) return node.handle(request)
    asked.push(request)
    return answer(request)
  })
  const view = render(
    <TabProviders client={client} locale={locale}>
      <TasksTab org={org} chart={chart} unit="top" />
    </TabProviders>,
  )
  return { ...view, asked }
}

/** Nothing of the tab is drawn: no tasks, no bars, no failure (the providers around it draw their own, empty, regions). */
const drawsNothing = (container: HTMLElement): boolean => container.querySelector('.ut, [aria-busy], [role="alert"], .region-failed') === null

describe('the タスク tab of a unit’s page', () => {
  it('reads the owner’s tickets of the org and draws the unit’s tasks', async () => {
    tab(() => json(sample))
    expect(await screen.findByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'View' })).toBeInTheDocument()
  })

  it('keeps the words it has while the answer is read, and bars where the values will be', async () => {
    const waiting: Array<(response: Response) => void> = []
    tab(() => new Promise<Response>((resolve) => waiting.push(resolve)))
    expect(await screen.findByText('Reading the tasks.')).toBeInTheDocument()
    expect([...document.querySelectorAll('.ut-views > *')].map((one) => one.textContent)).toEqual(['Tree', 'Board', 'Projects', 'List'])
    // They stand, and are not yet controls.
    expect(screen.queryByRole('button', { name: 'Board' })).not.toBeInTheDocument()
    expect(document.querySelectorAll('.ut-skeleton-row .skeleton').length).toBeGreaterThan(0)
    await waitFor(() => expect(waiting.length).toBeGreaterThan(0))
    for (const release of waiting) release(json(sample))
    expect(await screen.findByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
  })

  it('says it could not read, with the way to try again, and draws no view of what it did not read', async () => {
    tab(() => json({ error: 'The node is unavailable.' }, 503))
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument()
    expect(document.querySelector('.ut-views')).toBeNull()
    expect(screen.queryByText('No tasks')).not.toBeInTheDocument()
  })

  it('says the same in Japanese', async () => {
    tab(() => json(sample), 'ja')
    expect(await screen.findByRole('button', { name: 'プロジェクト' })).toBeInTheDocument()
  })

  it('is the region’s failure, with its retry, for its own org’s failed read beside an org that reads', async () => {
    const view = tab((request) => (new URL(request.url).pathname.includes('/orgs/acme/') ? json({ error: 'The node is unavailable.' }, 503) : json({ ...sample, org: 'lab' })), 'en', { tickets: true, moreOrgs: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(drawsNothing(view.container)).toBe(false)
  })

  it('shows the bars, not nothing, while its own org is still being read beside an org that has read', async () => {
    const waiting: Array<(response: Response) => void> = []
    tab((request) => (new URL(request.url).pathname.includes('/orgs/acme/') ? new Promise<Response>((resolve) => waiting.push(resolve)) : json({ ...sample, org: 'lab' })), 'en', { tickets: true, moreOrgs: true })
    await waitFor(() => expect(waiting.length).toBeGreaterThan(0))
    expect(screen.getByText('Reading the tasks.')).toBeInTheDocument()
    for (const release of waiting) release(json(sample))
    expect(await screen.findByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
  })
})
