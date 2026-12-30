import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { currentQueryClient, renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'
import { warmUnitPages } from '@/test/warmPages'

beforeAll(() => warmUnitPages(['goal']))

const NOW = new Date('2026-11-24T12:00:00Z')
const SCOPE = 'These numbers are for the whole org. Numbers for individual units are not available yet.'
const answerOf = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
/** The tab's read of the org's numbers (90 days), not another screen's. */
const isOutcomes = (request: Request) => {
  const url = new URL(request.url, 'http://mock.local')
  return url.pathname === '/api/orgs/acme/outcomes' && url.searchParams.get('days') === '90'
}
const numbers = () => screen.queryByRole('region', { name: 'KPIs' })
/** Whatever the screen could say of numbers that the viewer may not read. */
const HINT = /could not be read|whole org|Last number|No number|KPIs|Readings/

const open = (handler: (request: Request, node: ReturnType<typeof createTestNode>) => Promise<Response>, retryDelays: readonly number[] = [0]) => {
  // The tickets give the unit a tab to leave to.
  const node = createTestNode({ chart: 'goals', outcomes: true, tickets: true, now: NOW })
  const fetcher = vi.fn((request: Request) => handler(request, node))
  // The top unit has no target for the KPI of a unit below, so the org's other KPIs have a part of their own there.
  const view = renderApp({ path: '/org/acme/product?tab=results', node, client: createApiClient(fetcher), enrolled: true, retryDelays })
  return { outcomesReads: () => fetcher.mock.calls.filter(([request]) => isOutcomes(request)).length, ...view }
}

it('draws the org’s other KPIs under the targets for the owner, from one read, and an address of the old tab leads here', async () => {
  const { outcomesReads } = open((request, node) => node.handle(request))
  expect(await screen.findByRole('region', { name: 'KPIs' }, { timeout: 5000 })).toBeInTheDocument()
  expect(await screen.findByRole('article', { name: 'Activation' })).toBeInTheDocument()
  expect(screen.getAllByRole('article', { name: 'Activation' }), 'a KPI with a target is drawn once, with its target').toHaveLength(1)
  expect(screen.getAllByText(SCOPE)).toHaveLength(1)
  expect(outcomesReads()).toBe(1)
})

describe('a viewer the node refuses the org’s numbers', () => {
  beforeEach(() => vi.useFakeTimers({ now: NOW, shouldAdvanceTime: true }))
  afterEach(() => vi.useRealTimers())

  it.each([403, 404])('sees the targets, and nothing that says there is more, when the first answer is %s; it is not asked again', async (status) => {
    let hasHinted = false
    const watch = new MutationObserver(() => {
      if (HINT.test(document.querySelector('.unit-goal')?.textContent ?? '')) hasHinted = true
    })
    watch.observe(document.body, { childList: true, subtree: true, characterData: true })
    const { outcomesReads } = open((request, node) => (new URL(request.url, 'http://mock.local').pathname.startsWith('/api/orgs/acme/outcomes') ? Promise.resolve(answerOf({ error: 'not yours' }, status)) : node.handle(request)))
    expect(await screen.findByText('Target 41.5%, by Mar 31, 2027', undefined, { timeout: 5000 })).toBeInTheDocument()
    await act(() => vi.advanceTimersByTimeAsync(1000))
    const reads = outcomesReads()
    expect(reads).toBeGreaterThan(0)
    // The menu may read the same numbers, so a page that mounts after the refusal is answered asks once more; after that nothing asks again.
    expect(reads).toBeLessThanOrEqual(2)
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(outcomesReads()).toBe(reads)
    await act(async () => { await currentQueryClient().refetchQueries({ queryKey: ['outcomes'] }) })
    watch.disconnect()
    expect(numbers()).not.toBeInTheDocument()
    expect(hasHinted, 'not even for a moment').toBe(false)
  })

  it.each([403, 404])('loses the numbers and keeps the targets when a refresh returns %s', async (status) => {
    let isRefused = false
    const { outcomesReads } = open((request, node) => (isOutcomes(request) && isRefused ? Promise.resolve(answerOf({ error: 'not yours' }, status)) : node.handle(request)))
    expect(await screen.findByRole('region', { name: 'KPIs' }, { timeout: 5000 })).toBeInTheDocument()
    isRefused = true
    await act(async () => { await currentQueryClient().refetchQueries({ queryKey: ['outcomes'] }) })
    await waitFor(() => expect(numbers()).not.toBeInTheDocument())
    expect(screen.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    const reads = outcomesReads()
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(outcomesReads()).toBe(reads)
  })

  it.each([403, 404])('loses the numbers when the retry of a failed read is answered %s, and does not ask again', async (status) => {
    let isRetried = false
    const { outcomesReads } = open((request, node) => {
      if (!isOutcomes(request)) return node.handle(request)
      return Promise.resolve(isRetried ? answerOf({ error: 'not yours' }, status) : answerOf({ error: 'The node is restarting.' }, 500))
    }, [])
    expect(await screen.findByRole('alert', undefined, { timeout: 5000 })).toHaveTextContent('The node could not answer just now. Try again in a moment.')
    isRetried = true
    await userEvent.setup({ advanceTimers: vi.advanceTimersByTime }).click(screen.getByRole('button', { name: 'Try again' }))
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
    expect(numbers()).not.toBeInTheDocument()
    expect(screen.getByText('Target 41.5%, by Mar 31, 2027')).toBeInTheDocument()
    await act(() => vi.advanceTimersByTimeAsync(1000))
    const reads = outcomesReads()
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(outcomesReads()).toBe(reads)
  })

  it.each([403, 404])('does not bring the numbers back while a read refused with %s is asked again and not yet answered', async (status) => {
    let isHeld = false
    const { outcomesReads } = open((request, node) => {
      if (!isOutcomes(request)) return node.handle(request)
      return isHeld ? new Promise<Response>(() => undefined) : Promise.resolve(answerOf({ error: 'not yours' }, status))
    })
    expect(await screen.findByText('Target 41.5%, by Mar 31, 2027', undefined, { timeout: 5000 })).toBeInTheDocument()
    await waitFor(() => expect(currentQueryClient().getQueryState(['outcomes', 'acme', 90])?.status).toBe('error'))
    await act(() => vi.advanceTimersByTimeAsync(1000))
    isHeld = true
    let hasComeBack = false
    const watch = new MutationObserver(() => {
      if (/KPIs/.test(document.querySelector('.unit-goal')?.textContent ?? '')) hasComeBack = true
    })
    watch.observe(document.body, { childList: true, subtree: true, characterData: true })
    // Reading again keeps when the read failed; starting the query over forgets that too.
    const outcomesKey = { queryKey: ['outcomes'] }
    for (const readAgain of [() => currentQueryClient().refetchQueries(outcomesKey), () => currentQueryClient().resetQueries(outcomesKey)]) {
      const reads = outcomesReads()
      await act(async () => {
        void readAgain()
        await vi.advanceTimersByTimeAsync(1000)
      })
      expect(outcomesReads(), 'the answer is pending').toBeGreaterThan(reads)
      expect(numbers()).not.toBeInTheDocument()
    }
    watch.disconnect()
    expect(hasComeBack, 'not even for a moment').toBe(false)
  })

  it.each([403, 404])('does not show them for a moment to a viewer refused with %s who leaves the tab and comes back', async (status) => {
    let isHeld = false
    const { outcomesReads } = open((request, node) => {
      if (!isOutcomes(request)) return node.handle(request)
      return isHeld ? new Promise<Response>(() => undefined) : Promise.resolve(answerOf({ error: 'not yours' }, status))
    })
    const target = 'Target 41.5%, by Mar 31, 2027'
    expect(await screen.findByText(target, undefined, { timeout: 5000 })).toBeInTheDocument()
    await waitFor(() => expect(currentQueryClient().getQueryState(['outcomes', 'acme', 90])?.status).toBe('error'))
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime })
    await user.click(screen.getByRole('link', { name: 'Tasks' }))
    await waitFor(() => expect(document.querySelector('.unit-goal')).toBeNull())
    isHeld = true
    const reads = outcomesReads()
    await user.click(screen.getByRole('link', { name: 'Targets' }))
    expect(await screen.findByText(target)).toBeInTheDocument()
    await act(() => vi.advanceTimersByTimeAsync(1000))
    expect(numbers()).not.toBeInTheDocument()
    expect(outcomesReads(), 'a refusal is the same at every read').toBe(reads)
  })
})

it('keeps the numbers and the tab when another unit is chosen, without reading them again', async () => {
  const node = createTestNode({ chart: 'sample', outcomes: true, now: NOW })
  const fetcher = vi.fn((request: Request) => node.handle(request))
  const { history } = renderApp({ path: '/org/acme/dev?tab=goal', node, client: createApiClient(fetcher), enrolled: true })
  const shownKpis = () => within(screen.getByRole('region', { name: 'KPIs' })).getAllByRole('article').map((article) => article.getAttribute('aria-label'))
  const outcomesReads = () => fetcher.mock.calls.filter(([request]) => isOutcomes(request)).length
  await waitFor(() => expect(shownKpis().length).toBeGreaterThan(0), { timeout: 5000 })
  const before = shownKpis()
  expect(outcomesReads()).toBe(1)

  await userEvent.setup().click(screen.getByRole('button', { name: /^App$/ }))
  expect(await screen.findByRole('heading', { level: 2, name: 'App' })).toBeInTheDocument()
  expect(history.location.pathname).toBe('/org/acme/app')
  expect(history.location.search).toContain('tab=goal')
  expect(shownKpis()).toEqual(before)
  expect(outcomesReads()).toBe(1)
})
