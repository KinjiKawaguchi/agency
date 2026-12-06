import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { createQueryClient } from '../app/queryClient'
import { I18nProvider } from '../i18n'
import { createMockNode } from '../mock/node'
import { EffortSection } from './EffortSection'

const now = new Date('2026-11-19T12:00:00Z')
const refused = (status: number): Response => new Response(JSON.stringify({ error: 'The node says no.' }), { status, headers: { 'content-type': 'application/json' } })

/** The effort section over a mock node that lists effort, with the reads whose path ends in `failing` refused with `status`, and the paths asked. */
function over(failing: Record<string, number> = {}, options: { effort?: boolean } = {}) {
  const node = createMockNode({ evaluation: true, effort: options.effort ?? true, now })
  const asked: string[] = []
  const client = createApiClient(
    (request) => {
      const path = new URL(request.url).pathname
      asked.push(path)
      const status = Object.entries(failing).find(([end]) => path.endsWith(end))?.[1]
      return status === undefined ? node.handle(request) : Promise.resolve(refused(status))
    },
    { hostname: () => 'localhost', isOnline: () => true },
  )
  render(
    <I18nProvider initial="en">
      <QueryClientProvider client={createQueryClient([])}>
        <ApiProvider client={client}>
          <EffortSection org="acme" days={14} teamLabels={new Map()} />
        </ApiProvider>
      </QueryClientProvider>
    </I18nProvider>,
  )
  return asked
}

describe('where effort goes, as the evaluation page draws it', () => {
  it('says a failed read of what the node lists, in an alert, and asks nothing of the effort', async () => {
    const asked = over({ '/about': 403 })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByText('This node does not report effort by work type yet.')).not.toBeInTheDocument()
    expect(asked.some((path) => path.endsWith('/effort'))).toBe(false)
  })

  it('says the node does not report effort when it answers 404 for it, and that is no alert', async () => {
    over({ '/effort': 404 })
    expect(await screen.findByText('This node does not report effort by work type yet.')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('says a team could not answer for a 503, with the node’s reason', async () => {
    over({ '/effort': 503 })
    const alert = await screen.findByRole('alert')
    expect(alert).toHaveTextContent(/^A team could not report its effort right now: /)
  })

  it('says any other failure as it is, not as a team that could not answer', async () => {
    over({ '/effort': 403 })
    const alert = await screen.findByRole('alert')
    expect(alert).not.toHaveTextContent('A team could not report its effort right now')
    expect(alert.textContent).not.toBe('')
  })

  it('says each team’s plan could not be read when the org definition could not, and draws the effort', async () => {
    over({ '/orgs/acme': 403 })
    expect((await screen.findAllByText('The org’s plan for this team could not be read, so nothing is compared.')).length).toBeGreaterThan(0)
    await waitFor(() => expect(document.querySelector('.ev-alloc-row')).not.toBeNull())
  })

  it('draws a bar while the org definition is read, and never says its plan could not be read for it', async () => {
    const node = createMockNode({ evaluation: true, effort: true, now })
    const client = createApiClient((request) => (new URL(request.url).pathname.endsWith('/orgs/acme') ? new Promise<Response>(() => undefined) : node.handle(request)), { hostname: () => 'localhost', isOnline: () => true })
    render(
      <I18nProvider initial="en">
        <QueryClientProvider client={createQueryClient([])}>
          <ApiProvider client={client}>
            <EffortSection org="acme" days={14} teamLabels={new Map()} />
          </ApiProvider>
        </QueryClientProvider>
      </I18nProvider>,
    )
    await waitFor(() => expect(document.querySelector('.ev-alloc-row')).not.toBeNull())
    expect(screen.queryByText('The org’s plan for this team could not be read, so nothing is compared.')).not.toBeInTheDocument()
    expect(document.querySelector('.ev-plan-note [aria-busy="true"], [aria-busy="true"]')).not.toBeNull()
  })
})
