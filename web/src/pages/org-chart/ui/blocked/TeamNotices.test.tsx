import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClientProvider } from '@tanstack/react-query'
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from '@tanstack/react-router'
import { createQueryClient } from '@/api/queryClient'
import { ApiError } from '@/api/errors'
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
  it('has nothing to say of a team read from its own node, of a team still being read, or of a copy that says nothing', async () => {
    show([ready(), { status: 'loading', org: 'acme', team: 'web', label: 'Web' }, ready({ team: 'docs', label: 'Docs', source: { kind: 'replica', fetchedAt: '2026-12-04T01:00:00Z', triedAt: '2026-12-04T02:00:00Z' } })])
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(document.querySelector('.unit-blocked-notices')).toBeNull()
    expect(screen.queryByRole('button')).toBeNull()
  })

  it('names the teams that failed in one line, says their blocked work is not here and why, and has one button to read them again', async () => {
    const client = show([failed('app', 'App'), failed('web', 'Web'), ready({ team: 'docs', label: 'Docs' })])
    const line = await screen.findByRole('status')
    expect(line).toHaveTextContent('These teams could not be read, so their blocked work is not here: App, Web.')
    expect(screen.queryByText('Docs')).toBeNull()
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(screen.getByRole('button', { name: 'Read again' }))
    expect(invalidate.mock.calls.map(([filter]) => filter?.queryKey)).toEqual([[...TEAM_KEY, 'acme', 'app'], [...TEAM_KEY, 'acme', 'web']])
  })

  it('tells each cause once, in the order the teams failed, after the names, with a space between them', async () => {
    show([failed('app', 'App'), failed('web', 'Web', new ApiError('no', 404)), failed('docs', 'Docs')])
    const line = (await screen.findByRole('status')).querySelector('p') as HTMLElement
    expect(line.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'These teams could not be read, so their blocked work is not here: App, Web, Docs. The node cannot be reached. Try again in a moment. The node did not give the answer.',
    )
  })

  it('ends the sentence as Japanese does', async () => {
    show([failed('app', 'App'), failed('web', 'Web')], 'ja')
    expect((await screen.findByRole('status')).textContent).toMatch(/ここにありません: App, Web。[^\s.]/)
  })

  it('draws a line for each copy under a key of its own', async () => {
    const warn = vi.spyOn(console, 'error').mockImplementation(() => undefined)
    show([copy(), copy({ team: 'web', label: 'Web' })])
    await screen.findByText('Web')
    expect(document.querySelectorAll('.unit-blocked-notice.is-copy')).toHaveLength(2)
    expect(warn.mock.calls.filter(([message]) => String(message).includes('same key'))).toEqual([])
    warn.mockRestore()
  })

  it('says how old a copied view is that says why, with the team’s label, and has no line for a copy that says nothing', async () => {
    show([copy(), ready({ team: 'web', label: 'Web' })])
    const line = (await screen.findByText('App')).closest('.unit-blocked-notice') as HTMLElement
    expect(line.textContent).toMatch(/unreachable/)
    expect(screen.queryByText('Web')).toBeNull()
    expect(screen.getAllByRole('status')).toHaveLength(1)
  })

  it('reads a failed team and a copy again with the same button', async () => {
    const client = show([failed('web', 'Web'), copy()])
    const invalidate = vi.spyOn(client, 'invalidateQueries')
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Read again' }))
    expect(invalidate).toHaveBeenCalledTimes(2)
  })

  it('says it in Japanese', async () => {
    show([failed('web', 'Web')], 'ja')
    expect(await screen.findByRole('status')).toHaveTextContent('次のチームを読めませんでした。止まっている仕事はここにありません: Web。')
    expect(screen.getByRole('button', { name: 'もう一度読み込む' })).toBeInTheDocument()
  })
})
