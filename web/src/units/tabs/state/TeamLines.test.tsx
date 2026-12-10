import { render, screen, waitFor } from '@testing-library/react'
import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { createQueryClient } from '../../../app/queryClient'
import { I18nProvider } from '../../../i18n'
import type { TeamLine } from './participants'
import { TeamLines } from './TeamLines'

const place = { org: 'acme', team: 'app', label: 'App' }
const ready = (change: Partial<Extract<TeamLine, { status: 'ready' }>> = {}): TeamLine => ({ status: 'ready', ...place, source: { kind: 'local' }, ...change })

async function show(lines: readonly TeamLine[], locale: 'en' | 'ja' = 'en') {
  const router = createRouter({ routeTree: createRootRoute({ component: () => <TeamLines lines={lines} /> }), history: createMemoryHistory({ initialEntries: ['/'] }) })
  render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <I18nProvider initial={locale}>
        <RouterProvider router={router} />
      </I18nProvider>
    </QueryClientProvider>,
  )
  await screen.findByText(place.label)
}

describe('what each team of a unit says of itself', () => {
  it('has no line for a team that was read from its own node, whatever it counts', async () => {
    const router = createRouter({ routeTree: createRootRoute({ component: () => <TeamLines lines={[ready()]} /> }), history: createMemoryHistory({ initialEntries: ['/'] }) })
    render(
      <QueryClientProvider client={createQueryClient([0, 0])}>
        <I18nProvider initial="en">
          <RouterProvider router={router} />
        </I18nProvider>
      </QueryClientProvider>,
    )
    await waitFor(() => expect(document.querySelector('.us-teams')).toBeNull())
    expect(screen.queryByText(place.label)).toBeNull()
    expect(screen.queryByText(/participants are working/)).toBeNull()
  })

  it('says how old a copied view is that says why, with the team’s label, and has no line for a copy that says nothing', async () => {
    await show([ready({ source: { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z', error: 'unreachable' } }), ready({ team: 'web', label: 'Web' }), ready({ team: 'docs', label: 'Docs', source: { kind: 'replica', triedAt: '2026-12-04T02:00:00Z' } })])
    expect(screen.getAllByRole('status')).toHaveLength(1)
    expect(screen.getByRole('status').textContent).toMatch(/unreachable/)
    expect(screen.queryByText('Web')).toBeNull()
    expect(screen.queryByText('Docs')).toBeNull()
  })

  it('is a placeholder for a team still being read, and says a team that failed, with no count', async () => {
    await show([{ status: 'loading', org: 'acme', team: 'web', label: 'Web' }, { status: 'failed', ...place, failure: { error: new Error('down'), at: Date.now() } }])
    expect(screen.getAllByRole('status')[0]?.textContent).toMatch(/Could not load this team/)
    expect(document.querySelectorAll('.skeleton')).toHaveLength(1)
  })
})
