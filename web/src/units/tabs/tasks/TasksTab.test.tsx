import sample from '../../../../../testdata/client/tickets.json' with { type: 'json' }
import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import type { OrgChart } from '../../../api/clientApi'
import { createApiClient } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import { createQueryClient } from '../../../app/queryClient'
import { I18nProvider } from '../../../i18n'
import { createTestNode } from '../../../test/testDevice'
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

function tab(answer: (request: Request) => Response | Promise<Response>, locale: 'en' | 'ja' = 'en') {
  window.localStorage.clear()
  const node = createTestNode({ tickets: true })
  const client = createApiClient(async (request) => (new URL(request.url).pathname.endsWith('/tickets') ? answer(request) : node.handle(request)))
  return render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <ApiProvider client={client}>
        <I18nProvider initial={locale}>
          <TasksTab org="acme" chart={chart} unit="top" />
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
}

describe('the タスク tab of a unit’s page', () => {
  it('reads the owner’s tickets of the org and draws the unit’s tasks', async () => {
    tab(() => json(sample))
    expect(await screen.findByText('Ask for a passkey on the sign-in page')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Tasks 4' })).toBeInTheDocument()
  })

  it('keeps the words it has while the answer is read, and bars where the values will be', async () => {
    let release: (response: Response) => void = () => undefined
    tab(() => new Promise<Response>((resolve) => (release = resolve)))
    expect(await screen.findByText(/^Tasks/)).toBeInTheDocument()
    expect(screen.getByText('Reading the tasks.')).toBeInTheDocument()
    expect(screen.queryByText(/Tasks \d/)).not.toBeInTheDocument()
    release(json(sample))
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
})
