import { act, screen, waitFor, within } from '@testing-library/react'
import { createApiClient } from '@/api/client'
import type { OrgChart } from '@/api/clientApi'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'
import { orgProgress } from './parts'

// What the goals tab does with the numbers it shows when a later read of them is refused, and when it fails.

const NOW = new Date('2026-11-24T12:00:00Z')
const KEPT = /^This was read .+\. It cannot be read now\.$/
const TARGETS = 'Targets'
const BELOW = 'Targets of the units below'
const KPIS = 'KPIs'
const PROGRESS = 'Progress'
const READINGS = 'Readings'

beforeAll(async () => {
  await warmUnitPages(['goal'])
  await orgProgress.load()
})
beforeEach(() => vi.useFakeTimers({ now: NOW, shouldAdvanceTime: true }))
afterEach(() => vi.useRealTimers())

const READS = {
  'the org’s numbers': (path: string) => path === '/api/orgs/acme/outcomes',
  'the units’ own numbers': (path: string) => path.endsWith('/readings') && !path.endsWith('/outcomes/readings'),
  'the readings': (path: string) => path.endsWith('/outcomes/readings'),
  'the progress': (path: string) => path.endsWith('/progress'),
}
type Read = keyof typeof READS

/** A part of the tab; the tab itself is a region too, and has the name of its first part. */
const part = (name: string) => within(document.querySelector('.unit-goal') as HTMLElement).queryByRole('region', { name })
const notes = (name: string) => within(part(name) as HTMLElement).queryAllByText(KEPT)

/** Opens the tab with all its numbers there; `failNext` has the node answer the reads it names with a status from then on, and reads everything again. */
async function open({ hasFigures = true, hasOwnTargets = true }: { hasFigures?: boolean; hasOwnTargets?: boolean } = {}) {
  const node = createTestNode({ chart: 'goals', outcomes: true, progress: true, unitReadings: hasFigures, now: NOW })
  let failing: { reads: readonly Read[]; status: number } = { reads: [], status: 200 }
  const client = createApiClient(async (request) => {
    const { pathname } = new URL(request.url, 'http://mock.local')
    if (!hasOwnTargets && pathname === '/api/orgs/acme/chart') {
      const chart = (await (await node.handle(request)).json()) as OrgChart
      return Response.json({ ...chart, units: chart.units.map((one) => (one.id === 'product' ? { ...one, targets: [] } : one)) })
    }
    return failing.reads.some((read) => READS[read](pathname)) ? Response.json({ error: 'fixture' }, { status: failing.status }) : node.handle(request)
  })
  renderApp({ path: '/org/acme/product?tab=goal', node, client, enrolled: true, retryDelays: [] })
  await screen.findByRole('region', { name: READINGS }, { timeout: 5000 })
  await waitFor(() => expect(document.querySelector('.unit-goal [aria-busy=true], .unit-goal .skeleton')).toBeNull(), { timeout: 5000 })
  const failNext = async (reads: readonly Read[], status: number) => {
    failing = { reads, status }
    await act(async () => { await currentQueryClient().refetchQueries({ predicate: ({ queryKey }) => ['outcomes', 'readings', 'org-progress'].includes(String(queryKey[0])) }) })
  }
  return { failNext }
}

describe.each([403, 404])('a later read that the node refuses with %s', (status) => {
  it('takes the whole org’s numbers off the cards of the targets, and keeps the targets', async () => {
    const { failNext } = await open({ hasFigures: false })
    const card = () => screen.getByRole('article', { name: 'Activation' })
    expect(card()).toHaveTextContent('43.2%')
    await failNext(['the org’s numbers'], status)
    await waitFor(() => expect(card()).not.toHaveTextContent('43.2%'))
    expect(card()).toHaveTextContent('Target 50%, by Jun 30, 2027')
    expect(card().querySelector('.unit-goal-trend')).toBeNull()
    expect(within(card()).queryByRole('button')).not.toBeInTheDocument()
    expect(screen.queryByText(KEPT)).not.toBeInTheDocument()
  })

  it.each<Read>(['the org’s numbers', 'the units’ own numbers'])('takes the units’ own numbers off every card when it is of %s', async (read) => {
    const { failNext } = await open()
    const card = () => screen.getByRole('article', { name: 'Activation' })
    expect(card()).toHaveTextContent('47.2%')
    expect(part(BELOW)).toHaveTextContent('Met 1')
    await failNext([read], status)
    await waitFor(() => expect(card()).not.toHaveTextContent('47.2%'))
    expect(part(BELOW)).not.toHaveTextContent('Met')
    expect(part(BELOW)).toHaveTextContent('Activation Target 41.5%, by Mar 31, 2027')
    expect(screen.queryByText(KEPT)).not.toBeInTheDocument()
  })

  it.each([['the readings', READINGS], ['the progress', PROGRESS]] as const)('takes the part of %s away, and nothing else', async (read, name) => {
    const { failNext } = await open()
    expect(part(name)).toBeInTheDocument()
    await failNext([read], status)
    await waitFor(() => expect(part(name)).not.toBeInTheDocument())
    expect(screen.getByRole('article', { name: 'Activation' })).toHaveTextContent('47.2%')
    expect(screen.queryByText(KEPT)).not.toBeInTheDocument()
  })
})

describe('a later read that fails for another reason', () => {
  it('has no mark while every read works', async () => {
    const { failNext } = await open()
    await failNext([], 200)
    expect(screen.queryByText(KEPT)).not.toBeInTheDocument()
  })

  it.each([['the org’s numbers', [TARGETS, KPIS]], ['the units’ own numbers', [TARGETS]]] as const)('keeps the numbers of the cards and says once in each part when they were read, when it is of %s', async (read, parts) => {
    const { failNext } = await open()
    await failNext([read], 500)
    await waitFor(() => expect(parts.map((name) => notes(name).length)).toEqual(parts.map(() => 1)))
    expect(screen.getByRole('article', { name: 'Activation' })).toHaveTextContent('47.2%')
    expect(part(BELOW)).toHaveTextContent('Met 1')
    expect(part(KPIS)).toHaveTextContent('Lead time of a feature')
    expect(screen.getAllByText(KEPT)).toHaveLength(parts.length)
    await failNext([], 200)
    await waitFor(() => expect(screen.queryByText(KEPT)).not.toBeInTheDocument())
  })

  it.each([403, 404])('keeps nothing any longer once the node refuses with %s', async (status) => {
    const { failNext } = await open()
    const all = Object.keys(READS) as Read[]
    await failNext(all, 500)
    await waitFor(() => expect([TARGETS, KPIS, PROGRESS, READINGS].map((name) => notes(name).length)).toEqual([1, 1, 1, 1]))
    await failNext(all, status)
    await waitFor(() => expect(screen.queryByText(KEPT)).not.toBeInTheDocument())
    expect([KPIS, PROGRESS, READINGS].map(part)).toEqual([null, null, null])
    const card = screen.getByRole('article', { name: 'Activation' })
    expect(card).toHaveTextContent('Target 50%, by Jun 30, 2027')
    expect(card).not.toHaveTextContent('47.2%')
    expect(card.querySelector('.unit-goal-trend, .unit-goal-course, .skeleton')).toBeNull()
  })

  it('says the older time where two of the reads behind the cards stopped working one after the other', async () => {
    const { failNext } = await open()
    await act(() => vi.advanceTimersByTimeAsync(600_000))
    await failNext(['the org’s numbers'], 500)
    await waitFor(() => expect(notes(TARGETS)).toHaveLength(1))
    const first = notes(TARGETS)[0]?.textContent
    await act(() => vi.advanceTimersByTimeAsync(600_000))
    await failNext(['the org’s numbers', 'the units’ own numbers'], 500)
    // Until the second failure is drawn the line is the first one's in any case.
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(notes(TARGETS).map((note) => note.textContent)).toEqual([first])
  })

  it('says it over the units below where the unit has no target of its own', async () => {
    const { failNext } = await open({ hasOwnTargets: false })
    await failNext(['the units’ own numbers'], 500)
    await waitFor(() => expect(notes(BELOW)).toHaveLength(1))
    expect(part(BELOW)).toHaveTextContent('Met 1')
    expect(screen.getAllByText(KEPT)).toHaveLength(1)
  })

  it.each([['the readings', READINGS], ['the progress', PROGRESS]] as const)('keeps the part of %s and says in it when it was read', async (read, name) => {
    const { failNext } = await open()
    const before = part(name)?.textContent ?? ''
    await failNext([read], 500)
    await waitFor(() => expect(notes(name)).toHaveLength(1))
    expect(screen.getAllByText(KEPT)).toHaveLength(1)
    expect(part(name)?.textContent?.replace(notes(name)[0]?.textContent ?? '', '')).toBe(before)
  })
})
