import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { createQueryClient } from '@/api/queryClient'
import { TEAM_KEY } from '@/api/queries'
import { I18nProvider } from '@/i18n'
import type { TeamLine } from './blockedOf'
import { TeamNotices } from './TeamNotices'

const place = { org: 'acme', team: 'app', label: 'App' }
const ready = (change: Partial<Extract<TeamLine, { status: 'ready' }>> = {}): TeamLine => ({ status: 'ready', ...place, source: { kind: 'local' }, ...change })
const copy = (change: Partial<Extract<TeamLine, { status: 'ready' }>> = {}): TeamLine => ready({ source: { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z', error: 'unreachable' }, ...change })
const failed = (team: string, label: string, error = new Error('down')): TeamLine => ({ status: 'failed', org: 'acme', team, label, failure: { error, at: Date.now() } })

function show(lines: readonly TeamLine[], locale: 'en' | 'ja' = 'en') {
  const client = createQueryClient([0, 0])
  const router = createRouter({ routeTree: createRootRoute({ component: () => <TeamNotices lines={lines} /> }), history: createMemoryHistory({ initialEntries: ['/'] }) })
  render(
    <QueryClientProvider client={client}>
      <I18nProvider initial={locale}>
        <RouterProvider router={router} />
      </I18nProvider>
    </QueryClientProvider>,
  )
  return client
}

describe('what is said of the teams that could not be read as they are', () => {
  const line = async () => (await screen.findByRole('status')).querySelector('[data-slot="info"]')?.textContent

  it('has nothing to say of a team read from its own node, of a team still being read, or of a copy that says nothing', async () => {
    show([ready(), { status: 'loading', org: 'acme', team: 'web', label: 'Web' }, ready({ team: 'docs', label: 'Docs', source: { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z' } })])
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('says in one line the teams that failed and those shown as a copy, and reads them all again from one button', async () => {
    const client = show([failed('web', 'Web'), copy(), ready({ team: 'docs', label: 'Docs' })])
    expect(await line()).toBe('2 teams could not be read')
    expect(screen.getAllByRole('status')).toHaveLength(1)
    expect([...document.querySelectorAll('.teams-unread-team > b')].map((name) => name.textContent)).toEqual(['Web', 'App'])
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(screen.getByRole('button', { name: 'Read again' }))
    expect(invalidate.mock.calls.map(([filter]) => filter?.queryKey)).toEqual([[...TEAM_KEY, 'acme', 'web'], [...TEAM_KEY, 'acme', 'app']])
  })

  it('names the one team it has to say of', async () => {
    show([copy(), ready({ team: 'web', label: 'Web' })])
    expect(await line()).toBe('App could not be read')
  })

  it('says it in Japanese', async () => {
    show([failed('web', 'Web')], 'ja')
    expect(await line()).toBe('Webを読み込めませんでした')
    expect(screen.getByRole('button', { name: 'もう一度読み込む' })).toBeInTheDocument()
  })
})
