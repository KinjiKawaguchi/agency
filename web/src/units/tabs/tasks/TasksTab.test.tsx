import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import type { OrgChart } from '../../../api/clientApi'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { createQueryClient } from '../../../app/queryClient'
import { I18nProvider } from '../../../i18n'
import { createMockNode } from '../../../mock/node'
import TasksTab from './TasksTab'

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
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial={locale}>
          <TasksTab org={org} chart={chart} unit="top" />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  return { ...view, asked }
}

/** Long enough for a read that would be made again to be made: nothing waits on a timer that short, so a request that is not repeated by now is not coming. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 200))

describe('the タスク tab of a unit’s page', () => {
  it('reads the owner’s tickets of the org and draws the unit’s tasks', async () => {
    tab(() => json(sample))
    expect(await screen.findByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Tasks 4' })).toBeInTheDocument()
  })

  it('keeps the words it has while the answer is read, and bars where the values will be', async () => {
    const waiting: Array<(response: Response) => void> = []
    tab(() => new Promise<Response>((resolve) => waiting.push(resolve)))
    expect(await screen.findByText(/^Tasks/)).toBeInTheDocument()
    expect(screen.getByText('Reading the tasks.')).toBeInTheDocument()
    expect(screen.queryByText(/Tasks \d/)).not.toBeInTheDocument()
    await waitFor(() => expect(waiting.length).toBeGreaterThan(0))
    for (const release of waiting) release(json(sample))
    expect(await screen.findByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
  })

  it('says it could not read, with the way to try again, and draws no count', async () => {
    tab(() => json({ error: 'The node is unavailable.' }, 503))
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument()
    expect(screen.queryByText(/Tasks \d/)).not.toBeInTheDocument()
    expect(screen.queryByText('This unit has no tasks')).not.toBeInTheDocument()
  })

  it('says the same in Japanese', async () => {
    tab(() => json(sample), 'ja')
    expect(await screen.findByRole('button', { name: 'タスク 4' })).toBeInTheDocument()
  })

  it('is nothing at all for a viewer the node answers 403, and the node is not asked again', async () => {
    const view = tab(() => json({ error: 'Only the owner reads it.' }, 403))
    await settle()
    expect(view.container).toBeEmptyDOMElement()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
    expect(view.asked).toHaveLength(1)
    await settle()
    expect(view.asked).toHaveLength(1)
  })

  it('is nothing at all for an org the node says is not theirs (404)', async () => {
    const view = tab(() => json({ error: 'Not found.' }, 404))
    await settle()
    expect(view.container).toBeEmptyDOMElement()
    expect(view.asked).toHaveLength(1)
  })

  it('is nothing at all for a member the node hosts, and nothing is asked of the node', async () => {
    const view = tab(() => json(sample), 'en', { tickets: true, moreOrgs: false, guest: { member: 'carol', label: 'Carol' } })
    await settle()
    expect(view.container).toBeEmptyDOMElement()
    expect(view.asked).toHaveLength(0)
  })

  it('is nothing at all on a node that does not list the capability, and nothing is asked of it', async () => {
    const view = tab(() => json(sample), 'en', { moreOrgs: false })
    await settle()
    expect(view.container).toBeEmptyDOMElement()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(view.asked).toHaveLength(0)
  })

  it('is nothing at all for an org that is not one the viewer reads, though the node answers for their own', async () => {
    const view = tab(() => json(sample), 'en', { tickets: true, moreOrgs: false }, 'elsewhere')
    await settle()
    expect(view.container).toBeEmptyDOMElement()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('is nothing at all for its own org’s 403 even when another org of the viewer fails to read for another reason', async () => {
    const view = tab(
      (request) => (new URL(request.url).pathname.includes('/orgs/acme/') ? json({ error: 'Only the owner reads it.' }, 403) : json({ error: 'The node is unavailable.' }, 503)),
      'en',
      { tickets: true, moreOrgs: true },
    )
    await settle()
    expect(view.asked.length).toBeGreaterThanOrEqual(2)
    expect(view.container).toBeEmptyDOMElement()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
  })

  it('is the region’s failure, with its retry, for its own org’s failed read beside an org that reads', async () => {
    const view = tab((request) => (new URL(request.url).pathname.includes('/orgs/acme/') ? json({ error: 'The node is unavailable.' }, 503) : json({ ...sample, org: 'lab' })), 'en', { tickets: true, moreOrgs: true })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(view.container).not.toBeEmptyDOMElement()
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
