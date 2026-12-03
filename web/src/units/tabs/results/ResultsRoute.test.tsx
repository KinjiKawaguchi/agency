import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../../../api/client'
import { currentQueryClient, renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

it('opens the real results tab from its URL and keeps the org numbers when another unit is selected', async () => {
  const node = createTestNode({ chart: 'sample', outcomes: true, now: new Date('2026-11-24T12:00:00Z') })
  const fetcher = vi.fn((request: Request) => node.handle(request))
  const { history } = renderApp({ path: '/org/acme/dev?tab=results', node, client: createApiClient(fetcher), enrolled: true })
  const frame = await screen.findByRole('region', { name: 'Results' })
  expect(await within(frame).findByText('These numbers are for the whole org. Numbers for individual units are not available yet.')).toBeInTheDocument()
  const labels = within(frame).getAllByRole('article').map((article) => article.getAttribute('aria-label'))
  expect(labels.length).toBeGreaterThan(0)
  expect(within(frame).queryByRole('button')).not.toBeInTheDocument()
  const reads = () => fetcher.mock.calls.map(([request]) => new URL(request.url, 'http://mock.local')).filter((url) => url.pathname.endsWith('/outcomes') && url.searchParams.get('days') === '90')
  expect(reads().map((url) => url.pathname)).toEqual(['/api/orgs/acme/outcomes'])

  await userEvent.setup().click(screen.getByRole('button', { name: /^App$/ }))
  await waitFor(() => expect(history.location.pathname).toBe('/org/acme/app'))
  expect(history.location.search).toContain('tab=results')
  expect(within(frame).getAllByRole('article').map((article) => article.getAttribute('aria-label'))).toEqual(labels)
  expect(reads()).toHaveLength(1)
})

const answerOf = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
/** The tab's own read of the org's numbers (the page asks for 90 days), not another screen's. */
const isOutcomes = (request: Request) => {
  const url = new URL(request.url, 'http://mock.local')
  return url.pathname === '/api/orgs/acme/outcomes' && url.searchParams.get('days') === '90'
}
const resultsTab = () => screen.queryByRole('link', { name: 'Results' })

/** The page of a unit when the node refuses, or later stops giving, the org's numbers: the tab is not in the row and its frame draws nothing. */
describe('the results tab of a viewer the node refuses', () => {
  beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }))
  afterEach(() => vi.useRealTimers())
  const open = (handler: (request: Request, node: ReturnType<typeof createTestNode>) => Promise<Response>, retryDelays: readonly number[] = [0]) => {
    const node = createTestNode({ chart: 'sample', outcomes: true, now: new Date('2026-11-24T12:00:00Z') })
    const fetcher = vi.fn((request: Request) => handler(request, node))
    const view = renderApp({ path: '/units/dev?tab=results', node, client: createApiClient(fetcher), enrolled: true, retryDelays })
    return { fetcher, outcomesReads: () => fetcher.mock.calls.filter(([request]) => isOutcomes(request)).length, ...view }
  }

  it.each([403, 404])('has no tab and never asks again after an initial %s refusal', async (status) => {
    const { outcomesReads, history } = open((request, node) => (isOutcomes(request) ? Promise.resolve(answerOf({ error: 'not yours' }, status)) : node.handle(request)))
    await waitFor(() => expect(history.location.search).not.toContain('tab=results'))
    expect(resultsTab()).not.toBeInTheDocument()
    // The menu reads the same numbers, so a page that mounts after the refusal is answered asks once more; after that nothing asks again.
    const reads = outcomesReads()
    expect(reads).toBeLessThanOrEqual(2)
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(resultsTab()).not.toBeInTheDocument()
    expect(outcomesReads()).toBe(reads)
  })

  it.each([403, 404])('takes the tab away and stops asking when a refresh returns %s', async (status) => {
    let isRefused = false
    const { outcomesReads, history } = open((request, node) => (isOutcomes(request) && isRefused ? Promise.resolve(answerOf({ error: 'not yours' }, status)) : node.handle(request)))
    expect(await screen.findByRole('region', { name: 'Results' })).toBeInTheDocument()
    await waitFor(() => expect(resultsTab()).toBeInTheDocument())
    isRefused = true
    await act(async () => { await currentQueryClient().refetchQueries({ queryKey: ['outcomes'] }) })
    await waitFor(() => expect(resultsTab()).not.toBeInTheDocument())
    expect(history.location.search).not.toContain('tab=results')
    const reads = outcomesReads()
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(outcomesReads()).toBe(reads)
  })

  it.each([403, 404])('takes the tab away when the retry of a failed read is answered %s', async (status) => {
    // The menu and the page both ask for the numbers, and how many reads come before the viewer asks again depends on the machine's speed: every answer fails until the
    // viewer asks again, and every one after that is the refusal.
    let isRetried = false
    const { outcomesReads } = open((request, node) => {
      if (!isOutcomes(request)) return node.handle(request)
      return Promise.resolve(isRetried ? answerOf({ error: 'not yours' }, status) : answerOf({ error: 'The node is restarting.' }, 500))
    }, [])
    expect(await screen.findByRole('alert')).toHaveTextContent('Could not load KPIs. The node could not answer just now.')
    expect(screen.getByRole('alert')).not.toHaveTextContent('The node is restarting.')
    expect(resultsTab()).toBeInTheDocument()
    isRetried = true
    await userEvent.setup({ advanceTimers: vi.advanceTimersByTime }).click(screen.getByRole('button', { name: 'Try again' }))
    await waitFor(() => expect(resultsTab()).not.toBeInTheDocument())
    const asked = outcomesReads()
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(outcomesReads()).toBe(asked)
  })
})
