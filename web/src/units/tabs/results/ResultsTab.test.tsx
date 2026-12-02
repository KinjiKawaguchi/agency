import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient, type FetchLike } from '../../../api/client'
import { ApiProvider } from '../../../api/context'
import type { KpiSeries, Outcomes } from '../../../api/outcomesApi'
import { createQueryClient } from '../../../app/queryClient'
import { I18nProvider } from '../../../i18n'
import type { Locale } from '../../../i18n/locale'
import ResultsTab from './ResultsTab'

const measured: KpiSeries = {
  kpi: { id: 'shipped', label: 'Features shipped', kind: 'delivery', unit: 'count' },
  points: [{ date: '2026-11-22', value: 2 }, { date: '2026-11-24', value: 0 }],
}
const missing: KpiSeries = { kpi: { id: 'lead', label: 'Lead time', kind: 'delivery', unit: 'seconds' }, points: [] }
const answer = (series: KpiSeries[] = [measured, missing], org = 'acme'): Outcomes => ({
  org, days: 3, from: '2026-11-22', until: '2026-11-24', generatedAt: '2026-11-24T12:00:00Z', series,
})
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

function show(fetcher: FetchLike = () => Promise.resolve(json(answer())), locale: Locale = 'en', queryClient = new QueryClient({ defaultOptions: { queries: { retry: false, gcTime: 0 } } })) {
  const client = createApiClient(fetcher)
  const view = (org: string) => <QueryClientProvider client={queryClient}><ApiProvider client={client}><I18nProvider initial={locale}><ResultsTab org={org} /></I18nProvider></ApiProvider></QueryClientProvider>
  const result = render(view('acme'))
  return { queryClient, ...result, changeOrg: (org: string) => result.rerender(view(org)) }
}
const kpi = async (name = 'Features shipped') => within(await screen.findByRole('article', { name }))

it('reads only the chosen org outcomes and labels them as org numbers', async () => {
  const fetcher = vi.fn<FetchLike>(() => Promise.resolve(json(answer())))
  show(fetcher)
  const shown = await kpi()
  expect(shown.getByText('0', { selector: '.unit-results-value' })).toBeInTheDocument()
  expect(screen.getByText('These numbers are for the whole org. Numbers for individual units are not available yet.')).toHaveClass('muted', 'unit-results-scope')
  expect(fetcher).toHaveBeenCalledTimes(1)
  expect(fetcher.mock.calls[0]?.[0].method).toBe('GET')
  expect(fetcher.mock.calls[0]?.[0].url).toContain('/api/orgs/acme/outcomes?days=90')
  expect(screen.queryByRole('button')).not.toBeInTheDocument()
  expect(screen.queryByRole('textbox')).not.toBeInTheDocument()
  expect(screen.queryByText(/Enter a number|Show history|Settings|Cost on the same days/)).not.toBeInTheDocument()
})

it('keeps a missing number distinct from a real zero and dates the latest number', async () => {
  show()
  const shown = await kpi()
  expect(shown.getByText('0', { selector: '.unit-results-value' })).toBeInTheDocument()
  expect(shown.getByText('Last number entered: Nov 24')).toBeInTheDocument()
  const empty = await kpi('Lead time')
  expect(empty.getByText('No number has been entered yet.')).toBeInTheDocument()
  expect(empty.queryByText('0')).not.toBeInTheDocument()
  expect(empty.queryByRole('group')).not.toBeInTheDocument()
})

it('uses the node period and leaves missing days as gaps instead of zero', async () => {
  show()
  const shown = await kpi()
  expect(shown.getByLabelText('Nov 23: Features shipped No number')).toBeInTheDocument()
  expect(shown.getByLabelText('Nov 24: Features shipped 0')).toBeInTheDocument()
  expect(document.querySelectorAll('.ev-cell')).toHaveLength(3)
  expect(document.querySelector('.ev-line')?.getAttribute('d')).toBe('M16.67 0.00M83.33 100.00')
})

it('shows a before-period number only as dated history, never as a current value', async () => {
  show(() => Promise.resolve(json(answer([{ ...missing, before: { date: '2026-11-21', value: 120 } }]))))
  const shown = await kpi('Lead time')
  expect(shown.getByText('No number in this period.')).toBeInTheDocument()
  expect(shown.getByText('Last number: 2m, Nov 21.')).toBeInTheDocument()
  expect(document.querySelector('.unit-results-value')).toBeNull()
  expect(shown.queryByText('No number has been entered yet.')).not.toBeInTheDocument()
  expect(shown.queryByRole('group')).not.toBeInTheDocument()
})

it('lists negative series without clipping or dropping their signed numbers', async () => {
  show(() => Promise.resolve(json(answer([{ ...measured, points: [{ date: '2026-11-22', value: -3 }, { date: '2026-11-24', value: 2 }] }]))))
  const shown = await kpi()
  expect(shown.getByRole('list', { name: 'Numbers' })).toHaveTextContent('Nov 22-3Nov 242')
  expect(shown.queryByRole('group')).not.toBeInTheDocument()
  expect(shown.getByText('2', { selector: '.unit-results-value' })).toBeInTheDocument()
})

it('keeps each KPI currency instead of converting it to dollars', async () => {
  const money = { ...measured, kpi: { ...measured.kpi, unit: 'money' as const, currency: 'JPY' }, points: [{ date: '2026-11-24', value: 1350000 }] }
  show(() => Promise.resolve(json(answer([money]))))
  expect((await kpi()).getByText('¥1,350,000', { selector: '.unit-results-value' })).toBeInTheDocument()
})

it.each(['en', 'ja'] as const)('shows only the specified empty state when the org has no KPIs (%s)', async (locale) => {
  show(() => Promise.resolve(json(answer([]))), locale)
  const title = locale === 'en' ? 'This unit has no results yet' : 'この単位の成果は、まだありません'
  expect(await screen.findByRole('heading', { name: title })).toBeInTheDocument()
  expect(screen.getAllByRole('heading')).toHaveLength(1)
  expect(document.querySelector('.unit-results-scope')).toBeNull()
  expect(screen.queryByRole('article')).not.toBeInTheDocument()
  expect(screen.queryByRole('button')).not.toBeInTheDocument()
})

it('keeps the heading and scope while loading without inventing numbers or emptiness', async () => {
  let release!: (response: Response) => void
  show(() => new Promise((resolve) => { release = resolve }))
  expect(screen.getByRole('heading', { name: 'KPIs' })).toBeInTheDocument()
  expect(screen.getByText(/These numbers are for the whole org/)).toBeInTheDocument()
  expect(screen.getByRole('status')).toHaveAttribute('aria-busy', 'true')
  expect(document.querySelector('.skeleton')).not.toBeNull()
  expect(screen.queryByRole('article')).not.toBeInTheDocument()
  expect(screen.queryByText('This unit has no results yet')).not.toBeInTheDocument()
  await act(async () => release(json(answer())))
  await kpi()
})

it('shows the failed read and retries without treating it as no KPIs', async () => {
  const fetcher = vi.fn<FetchLike>().mockResolvedValueOnce(json({ error: 'The numbers could not be read.' }, 500)).mockImplementation(() => Promise.resolve(json(answer())))
  show(fetcher)
  expect(await screen.findByRole('alert')).toHaveTextContent('The numbers could not be read.')
  expect(screen.queryByText('This unit has no results yet')).not.toBeInTheDocument()
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await kpi()
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
})

it('reports a refresh failure instead of silently presenting retained numbers as fresh', async () => {
  const fetcher = vi.fn<FetchLike>().mockImplementationOnce(() => Promise.resolve(json(answer()))).mockResolvedValueOnce(json({ error: 'The node is restarting.' }, 500)).mockImplementation(() => Promise.resolve(json(answer())))
  const { queryClient } = show(fetcher)
  await kpi()
  await act(async () => { await queryClient.refetchQueries({ queryKey: ['outcomes'] }) })
  expect(await screen.findByRole('alert')).toHaveTextContent('The node is restarting.')
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
  await kpi()
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
})

it('does not retain the previous org failure after changing orgs', async () => {
  const fetcher = vi.fn<FetchLike>().mockImplementation((request) => Promise.resolve(request.url.includes('/acme/') ? json({ error: 'The node is restarting.' }, 500) : json(answer([{ ...measured, kpi: { ...measured.kpi, label: 'Other org numbers' } }], 'other'))))
  const { changeOrg, queryClient } = show(fetcher)
  expect(await screen.findByRole('alert')).toHaveTextContent('The node is restarting.')
  queryClient.setQueryData(['outcomes', 'other', 90], answer([{ ...measured, kpi: { ...measured.kpi, label: 'Other org numbers' } }], 'other'))
  changeOrg('other')
  await kpi('Other org numbers')
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  expect(fetcher).toHaveBeenCalledTimes(1)
})

it('removes one org numbers while the next org is still loading', async () => {
  let release!: (response: Response) => void
  const fetcher = vi.fn<FetchLike>().mockResolvedValueOnce(json(answer())).mockImplementation(() => new Promise((resolve) => { release = resolve }))
  const { changeOrg } = show(fetcher)
  await kpi()
  changeOrg('other')
  await waitFor(() => expect(screen.queryByRole('article')).not.toBeInTheDocument())
  expect(screen.getByRole('status')).toBeInTheDocument()
  await act(async () => release(json(answer([], 'other'))))
  expect(await screen.findByRole('heading', { name: 'This unit has no results yet' })).toBeInTheDocument()
})

it('uses the approved Japanese scope sentence and the mock missing-number words', async () => {
  show(undefined, 'ja')
  await kpi()
  expect(screen.getByText('組織全体の数字です。単位ごとの数字は、まだありません。')).toHaveClass('muted', 'unit-results-scope')
  expect(screen.getByText('数字は、まだ入っていません。')).toBeInTheDocument()
})


it('scales the trend above its largest number without clipping it to the ceiling', async () => {
  const series = { ...measured, points: [{ date: '2026-11-22', value: 7 }, { date: '2026-11-24', value: 3 }] }
  show(() => Promise.resolve(json(answer([series]))))
  await kpi()
  expect([...document.querySelectorAll('.ev-axis span')].map((tick) => tick.textContent)).toEqual(['10', '5', '0'])
  expect(document.querySelector('.ev-line')).toHaveAttribute('d', 'M16.67 30.00M83.33 70.00')
})

it.each([
  ['en', ['¥2M', '¥1M', '¥0']],
  ['ja', ['￥200万', '￥100万', '￥0']],
] as const)('labels the axis in the KPI currency and compact locale format (%s)', async (locale, ticks) => {
  const money = { ...measured, kpi: { ...measured.kpi, unit: 'money' as const, currency: 'JPY' }, points: [{ date: '2026-11-24', value: 1350000 }] }
  show(() => Promise.resolve(json(answer([money]))), locale)
  await kpi()
  expect([...document.querySelectorAll('.ev-axis span')].map((tick) => tick.textContent)).toEqual(ticks)
})

it.each([403, 404])('shows nothing and never polls after an initial %s refusal', async (status) => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  const queryClient = createQueryClient([0])
  try {
    const fetcher = vi.fn<FetchLike>().mockResolvedValue(json({ error: 'not yours' }, status))
    const { container, changeOrg } = show(fetcher, 'en', queryClient)
    await waitFor(() => expect(container).toBeEmptyDOMElement())
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(container).toBeEmptyDOMElement()
    expect(fetcher).toHaveBeenCalledTimes(1)
    fetcher.mockImplementation(() => Promise.resolve(json(answer([measured], 'other'))))
    changeOrg('other')
    await kpi()
    expect(fetcher).toHaveBeenCalledTimes(2)
    expect(fetcher.mock.calls.at(-1)?.[0].url).toContain('/api/orgs/other/outcomes?days=90')
  } finally {
    queryClient.clear()
    vi.useRealTimers()
  }
})

it.each([403, 404])('removes retained numbers and stops polling when a refresh returns %s', async (status) => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  const queryClient = createQueryClient([0])
  try {
    const fetcher = vi.fn<FetchLike>().mockResolvedValueOnce(json(answer())).mockImplementation(() => Promise.resolve(json({ error: 'not yours' }, status)))
    const { container } = show(fetcher, 'en', queryClient)
    await kpi()
    await act(async () => { await queryClient.refetchQueries({ queryKey: ['outcomes'] }) })
    await waitFor(() => expect(container).toBeEmptyDOMElement())
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(container).toBeEmptyDOMElement()
    expect(fetcher).toHaveBeenCalledTimes(2)
  } finally {
    queryClient.clear()
    vi.useRealTimers()
  }
})

it.each([403, 404])('stops the failure retry when its next answer is %s', async (status) => {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  const queryClient = createQueryClient([])
  try {
    const fetcher = vi.fn<FetchLike>().mockResolvedValueOnce(json({ error: 'The node is restarting.' }, 500)).mockImplementation(() => Promise.resolve(json({ error: 'not yours' }, status)))
    const { container } = show(fetcher, 'en', queryClient)
    expect(await screen.findByRole('alert')).toHaveTextContent('The node is restarting.')
    await act(() => vi.advanceTimersByTimeAsync(30_000))
    await waitFor(() => expect(container).toBeEmptyDOMElement())
    await act(() => vi.advanceTimersByTimeAsync(90_000))
    expect(container).toBeEmptyDOMElement()
    expect(fetcher).toHaveBeenCalledTimes(2)
  } finally {
    queryClient.clear()
    vi.useRealTimers()
  }
})
