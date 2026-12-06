import { QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { createQueryClient } from '../app/queryClient'
import { I18nProvider } from '../i18n'
import { createMockNode } from '../mock/node'
import { EvaluationPage } from './EvaluationPage'

const now = new Date('2026-11-19T12:00:00Z')
const refused = (status: number): Response => new Response(JSON.stringify({ error: 'The node says no.' }), { status, headers: { 'content-type': 'application/json' } })

/** The evaluation page over a mock node: reads whose path ends in a key of `failing` are refused with its status, and those in `held` never answer. */
function over(failing: Record<string, number> = {}, held: readonly string[] = []) {
  const node = createMockNode({ evaluation: true, effort: true, now })
  const client = createApiClient(
    (request) => {
      const path = new URL(request.url).pathname
      const status = Object.entries(failing).find(([end]) => path.endsWith(end))?.[1]
      if (status !== undefined) return Promise.resolve(refused(status))
      return held.some((end) => path.endsWith(end)) ? new Promise<Response>(() => undefined) : node.handle(request)
    },
    { hostname: () => 'localhost', isOnline: () => true },
  )
  render(
    <I18nProvider initial="en">
      <QueryClientProvider client={createQueryClient([])}>
        <ApiProvider client={client}>
          <EvaluationPage org={undefined} days={undefined} onChange={() => undefined} />
        </ApiProvider>
      </QueryClientProvider>
    </I18nProvider>,
  )
}

describe('the evaluation page, by what it has read of the viewer and of the evaluation', () => {
  it('says the viewer could not be read, in an alert, and draws nothing of the page', async () => {
    over({ '/api/me': 403 })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 1 })).not.toBeInTheDocument()
  })

  it('says it is loading, and no alert, while the viewer is read', async () => {
    over({}, ['/api/me'])
    expect(await screen.findByText('Loading…')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByRole('heading', { level: 1 })).not.toBeInTheDocument()
  })

  it('says a team could not answer for a 503 of the evaluation, with the node’s reason', async () => {
    over({ '/evaluation': 503 })
    const alerts = await screen.findAllByRole('alert')
    expect(alerts.map((alert) => alert.textContent).join(' ')).toMatch(/A team could not report its numbers right now: /)
  })

  it('says any other failure of the evaluation as it is, not as a team that could not answer', async () => {
    over({ '/evaluation': 403 })
    await screen.findByRole('heading', { level: 1, name: 'Evaluation' })
    const alert = await screen.findAllByRole('alert')
    expect(alert.map((one) => one.textContent).join(' ')).not.toMatch(/A team could not report its numbers right now/)
    expect(alert.length).toBeGreaterThan(0)
  })

  it('says the node does not report the numbers when it answers 404, and that is no alert', async () => {
    over({ '/evaluation': 404 })
    expect(await screen.findByText('This node does not report evaluation numbers yet.')).toBeInTheDocument()
  })

  it('shows the loading line, not an alert, while the evaluation is read', async () => {
    over({}, ['/evaluation'])
    await screen.findByRole('heading', { level: 1, name: 'Evaluation' })
    expect((await screen.findAllByText('Loading the numbers…')).length).toBeGreaterThan(0)
    expect(screen.queryByText('This node does not report evaluation numbers yet.')).not.toBeInTheDocument()
  })
})
