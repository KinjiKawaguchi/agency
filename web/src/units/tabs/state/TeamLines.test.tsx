import { render, screen } from '@testing-library/react'
import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { createQueryClient } from '../../../app/queryClient'
import { I18nProvider } from '../../../i18n'
import type { TeamLine } from './participants'
import { TeamLines } from './TeamLines'

const place = { org: 'acme', team: 'app', label: 'App' }
const ready = (change: Partial<Extract<TeamLine, { status: 'ready' }>> = {}): TeamLine => ({ status: 'ready', ...place, source: { kind: 'local' }, working: 1, total: 3, waitingOnYou: 0, ...change })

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
  it('says how many are working of how many, and nothing of waiting when nobody waits', async () => {
    await show([ready()])
    expect(screen.getByText('1 of 3 participants are working.')).toBeInTheDocument()
    expect(screen.queryByRole('link')).toBeNull()
    expect(document.querySelector('.skeleton')).toBeNull()
  })

  it('says one participant waiting, and several, as a link to the requests of that team', async () => {
    await show([ready({ waitingOnYou: 1 }), ready({ team: 'web', label: 'Web', waitingOnYou: 3 })])
    expect(screen.getByRole('link', { name: '1 is waiting for your answer.' })).toHaveAttribute('href', '/desk?team=acme%2Fapp')
    expect(screen.getByRole('link', { name: '3 are waiting for your answer.' })).toHaveAttribute('href', '/desk?team=acme%2Fweb')
  })

  it('says how old a copied view is, and does not for one the node holds', async () => {
    await show([ready({ source: { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z', error: 'unreachable' } }), ready({ team: 'web', label: 'Web' })])
    expect(screen.getAllByRole('status')).toHaveLength(1)
    expect(screen.getByRole('status').textContent).toMatch(/unreachable/)
  })

  it('is a placeholder for a team still being read, with no count, and says a team that failed, with no count', async () => {
    await show([{ status: 'loading', org: 'acme', team: 'web', label: 'Web' }, { status: 'failed', ...place, failure: { error: new Error('down'), at: Date.now() } }])
    expect(screen.queryByText(/participants are working/)).toBeNull()
    expect(screen.getAllByRole('status')[0]?.textContent).toMatch(/Could not load this team/)
    expect(document.querySelectorAll('.skeleton')).toHaveLength(1)
  })

  it('says it in Japanese, the team’s label as it is', async () => {
    await show([ready({ waitingOnYou: 2 })], 'ja')
    expect(screen.getByText('メンバー 3 人のうち 1 人が作業中です。')).toBeInTheDocument()
    expect(screen.getByText('メンバー 2 人があなたの返事を待っています。')).toBeInTheDocument()
    expect(screen.getByText('App')).toBeInTheDocument()
  })
})
